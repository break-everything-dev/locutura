//! Everything outside the text box: words on the picture, descriptions, and the search for the box.

use std::time::Duration;

use locutura_casting::Research;
use locutura_core::{Area, Areas, AssistantKind, Describe, Kind, Moment, Settings};
use locutura_protocol::Answer;
use locutura_sight::Glance;

use super::Desk;
use super::games::key_if_any;
use super::reading::EMPTY;
use super::search::{Search, is_same};
use super::troubles::Place;
use super::watching::{Elsewhere, GoodLines, PAUSE};
use crate::client::Question;
use crate::eyes::{EyesOrder, Photo, beside};
use crate::photograph;
use crate::scene::{NOT_FETCHED, SceneNews, SceneOrder};
use crate::world::Places;

/// Between two descriptions that nobody has asked for.
const DESCRIBE_AGAIN: Duration = Duration::from_secs(20);
/// So often is a name plate looked for. After that the game probably has none.
const SEARCHES_FOR_NAME: u32 = 20;

impl Desk {
    /// Has pictures of the whole window taken when it is time.
    pub(super) fn look_around(&mut self) {
        let now = self.now;
        let is_due = |due: Option<Moment>| due.is_some_and(|due| due <= now);
        let looks = self.looks_around();
        let Some(game) = &mut self.game else { return };
        if is_due(game.search_due()) {
            game.search.as_mut().map(Search::begin);
            self.photograph(Self::search_on);
        }
        let Some(game) = &mut self.game else { return };
        if looks && is_due(game.scenery.due()) {
            game.scenery.begin();
            self.photograph(Self::look_at_surroundings);
        }
    }

    /// Whether anybody cares for what is outside the text box.
    pub(super) fn looks_around(&self) -> bool {
        self.looks_for_words() || self.describes_changes()
    }

    /// Whether to look for words on the picture: because the player wants to hear them, or the options of a
    /// choice, or because nobody may press "next" where there is something to choose.
    fn looks_for_words(&self) -> bool {
        let Settings { scene, reading, .. } = &self.settings;
        (scene.words || reading.choices || reading.press_next) && !self.is_blind
    }

    /// Whether every new scene is to be described.
    fn describes_changes(&self) -> bool {
        self.settings.scene.describe == Describe::OnChange
            && self.settings.assistant.kind != AssistantKind::None
            && !self.settings.offline
    }

    /// Has a picture of the window taken, and goes on with it if the window is still the same.
    pub(super) fn photograph(&self, then: impl FnOnce(&mut Self, Result<Photo, String>) + Send + 'static) {
        let Some(number) = self.game.as_ref().map(|game| game.number) else { return };
        let desk = self.ways.desk.clone();
        let whom = move |photo| {
            let _ = desk.send(super::Message::Then(Box::new(move |desk: &mut Self| {
                if desk.is_current(number) {
                    then(desk, photo);
                }
            })));
        };
        // Without eyes, the program is about to end.
        let _ = self.ways.eyes.send(EyesOrder::Photograph(Box::new(whom)));
    }

    fn look_at_surroundings(&mut self, photo: Result<Photo, String>) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        let photo = match photo {
            Ok(photo) if game.box_rests && game.scenery.is_worth_a_look(photo.number) => photo,
            _ => return game.scenery.done(now, game.box_rests),
        };
        self.notice_new_scene(&photo);
        let looks_for_words = self.looks_for_words();
        let Some(game) = &mut self.game else { return };
        if !looks_for_words {
            return game.scenery.done(now, game.box_rests);
        }
        // Either a line is complete, or there is none and the player has to choose without a question.
        let is_empty = game.empty_since.is_some_and(|since| now.since(since) >= EMPTY);
        let (session, areas, waits) = (game.number, game.areas(), game.on_screen.is_some() || is_empty);
        self.order_scene(SceneOrder::Look { session, photo, areas, waits });
    }

    /// Has the picture described if it shows another scene than before and the player wants that.
    fn notice_new_scene(&mut self, photo: &Photo) {
        if !self.describes_changes() {
            return;
        }
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        let glance = Glance::at(&photo.picture);
        let is_new = game.glance.as_ref().is_none_or(|before| glance.is_another_scene(before));
        if is_new && now >= game.describe_at {
            (game.glance, game.describe_at) = (Some(glance), now + DESCRIBE_AGAIN);
            self.describe_photo(photo, None);
        }
    }

    fn search_on(&mut self, photo: Result<Photo, String>) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        let areas = game.areas();
        let Some(search) = &mut game.search else { return };
        match photo {
            Ok(photo) if search.is_worth_a_look(photo.number) => {
                let (session, known) = (game.number, search.is_check().then_some(areas));
                self.order_scene(SceneOrder::Find { session, photo, known });
            }
            Ok(_) => search.postpone(now),
            Err(why) => search.give_up(&why, now),
        }
    }

    pub(super) fn see_surroundings(&mut self, news: SceneNews) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        match news {
            SceneNews::Words(words) => {
                game.scenery.done(now, game.box_rests);
                self.troubles.set(Place::Scene, None);
                game.has_choice |= words.iter().any(|(kind, _)| *kind == Kind::Choice);
                // Whether options are read has a setting of its own, which the pacing knows.
                let all = self.settings.scene.words;
                for (kind, text) in words.into_iter().filter(|(kind, _)| all || *kind == Kind::Choice) {
                    self.add_aside(kind, text);
                }
            }
            SceneNews::Found(result) => {
                let known = game.areas();
                let Some(found) = game.search.as_mut().and_then(|search| search.note(result, known, now))
                else {
                    return;
                };
                game.search = None;
                self.take_found(found);
            }
            SceneNews::Cannot(why) => {
                self.is_blind = why.is_none();
                game.scenery.failed(now, game.box_rests);
                if let Some(search) = &mut game.search {
                    search.give_up(why.as_deref().unwrap_or(NOT_FETCHED), now);
                }
                if self.is_blind {
                    game.search = None;
                }
                self.troubles.set(Place::Scene, why);
            }
        }
    }

    /// Finds the text box because somebody has asked for it.
    pub(super) fn find_areas(&mut self, question: Question) {
        let now = self.now;
        match &mut self.game {
            None => question.fail(super::requests::NO_GAME),
            Some(_) if self.is_blind => question.fail(NOT_FETCHED),
            Some(game) => game.search.get_or_insert_with(|| Search::new(now)).ask(question, now),
        }
    }

    fn take_found(&mut self, found: super::search::Found) {
        if found.questions.is_empty() {
            return self.use_found(found.places);
        }
        for question in found.questions {
            match found.places {
                Some(Places { areas, sure, .. }) => {
                    question.answer(Answer::Areas { areas, confidence: sure });
                }
                None => question.fail(
                    "No text box was found. Try again while the game shows a line of dialogue, or mark it yourself.",
                ),
            }
        }
    }

    /// Nobody has asked, so nobody will decide: what was found counts until the player says otherwise, or
    /// until the box has been read well for a few lines. Then only the plate with the names is taken over.
    fn use_found(&mut self, found: Option<Places>) {
        let Some(game) = &mut self.game else { return };
        let Some(found) = found else { return self.check_again() };
        game.checks_in_vain = 0;
        let known = game.profile.areas;
        let is_empty = game.on_screen.is_none();
        let elsewhere = if found.is_page {
            Elsewhere::Page(found.areas)
        } else if game.page.is_some() {
            Elsewhere::Back
        } else if known.approved {
            return self.check_again();
        } else {
            let better = better(known, found.areas, &game.good_lines, is_empty);
            if are_same(known, better) {
                return;
            }
            Elsewhere::Box(better)
        };
        game.found = Some(elsewhere);
        if known.text.is_none() || is_empty {
            self.move_box();
        }
    }

    /// The box is empty. That may be a pause in the story, or the text stands somewhere else now: a whole page
    /// of it, or a box in another place.
    pub(super) fn check_empty_box(&mut self) {
        /// So often the pause doubles.
        const DOUBLES: u32 = 2;

        let now = self.now;
        if let Some(game) = &mut self.game
            && game.on_screen.is_none()
            && game.profile.areas.text.is_some()
            && game.search.is_none()
            && !self.is_blind
        {
            game.search = Some(Search::check(now + PAUSE * 2_u32.pow(game.checks_in_vain.min(DOUBLES))));
        }
    }

    /// A text goes on after it was complete, so it may be a page to which line after line is added, until it no
    /// longer fits into the box.
    pub(super) fn check_growing_text(&mut self) {
        let now = self.now;
        if let Some(game) = self.game.as_mut().filter(|game| game.page.is_none())
            && !self.is_blind
        {
            game.is_growing = true;
            game.search.get_or_insert_with(|| Search::check(now));
        }
    }

    /// There was no better box. As long as this one stays empty, that may change, or as long as the text grows:
    /// what does not fit into the box is not seen by those who follow it.
    fn check_again(&mut self) {
        /// A player reads a paragraph meanwhile.
        const GROWS: Duration = Duration::from_secs(2);

        let now = self.now;
        let Some(game) = &mut self.game else { return };
        if game.on_screen.is_none() {
            game.checks_in_vain += 1;
            self.check_empty_box();
        } else if game.is_growing && game.page.is_none() {
            game.search = Some(Search::check(now + GROWS));
        }
    }

    /// The box is not empty any more, so it seems to be the right one. A page may be over with every new text.
    pub(super) fn check_new_text(&mut self) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        game.checks_in_vain = 0;
        game.search.take_if(|search| search.is_check() && !search.is_asked_for() && search.is_waiting());
        if game.page.is_some() {
            game.search.get_or_insert_with(|| Search::check(now));
        } else {
            self.search_for_name();
        }
    }

    /// Where nobody has spoken yet, there is no name plate to be found. It comes with a later line, so every
    /// new one is worth a search, but no line is worth two.
    fn search_for_name(&mut self) {
        let now = self.now;
        if let Some(game) = &mut self.game
            && !game.profile.areas.approved
            && game.profile.areas.text.is_some()
            && game.profile.areas.name.is_none()
            && game.searches_for_name < SEARCHES_FOR_NAME
            && game.search.is_none()
            && !self.is_blind
        {
            game.searches_for_name += 1;
            game.search = Some(Search::check(now));
        }
    }

    /// Something is wrong with the text box. If nobody has approved it, it may be the wrong place.
    pub(super) fn doubt_text_box(&mut self) {
        let now = self.now;
        if let Some(game) = &mut self.game
            && !game.profile.areas.are_kept()
            && !self.is_blind
        {
            let is_known = game.profile.areas.text.is_some();
            game.search.get_or_insert_with(|| if is_known { Search::check(now) } else { Search::new(now) });
        }
    }

    /// Describes the picture because the player wants it.
    pub(super) fn describe(&mut self, question: Option<Question>) {
        let refusal = if self.game.is_none() {
            Some(super::requests::NO_GAME.to_owned())
        } else if self.settings.offline {
            Some(locutura_casting::ResearchError::Offline.to_string())
        } else if self.settings.assistant.kind == AssistantKind::None {
            Some(NO_ASSISTANT.to_owned())
        } else {
            None
        };
        if let Some(why) = refusal {
            match question {
                Some(question) => question.fail(why),
                None => self.add_aside(Kind::Scene, why),
            }
            return;
        }
        self.photograph(|desk, photo| match photo {
            Ok(photo) => desk.describe_photo(&photo, question),
            Err(why) => {
                if let Some(question) = question {
                    question.fail(why);
                }
            }
        });
    }

    fn describe_photo(&self, photo: &Photo, question: Option<Question>) {
        let (picture, settings) = (photo.picture.clone(), self.settings.clone());
        let Some(number) = self.game.as_ref().map(|game| game.number) else { return };
        self.later(
            &self.ways.errands,
            move |ways| {
                let small = photograph::png_within(&picture, 448, 256)?;
                let research = Research::new(ways.world.web.clone(), &settings, key_if_any());
                research.describe(&small).map_err(|error| error.to_string())
            },
            move |desk, description: Result<String, String>| {
                match &description {
                    Ok(text) if desk.is_current(number) => desk.add_aside(Kind::Scene, text.clone()),
                    Ok(_) => {}
                    Err(why) => desk.troubles.set(Place::Scene, Some(why.clone())),
                }
                if let Some(question) = question {
                    question.settle(description.map(|_| Answer::Done));
                }
            },
        );
    }

    pub(super) fn order_scene(&self, order: SceneOrder) {
        // Without that thread, the program is about to end.
        let _ = self.ways.scene.send(order);
    }
}

/// What a player without an assistant hears instead of a description.
const NO_ASSISTANT: &str = "To describe pictures, Locutura needs an assistant. Choose one in the settings.";

/// Whether most of two boxes is the same.
pub(super) fn is_nearly(one: Option<Area>, other: Option<Area>) -> bool {
    let (Some(one), Some(other)) = (one, other) else { return false };
    let common = |from: [f32; 2], long: [f32; 2]| {
        let end = (from[0] + long[0]).min(from[1] + long[1]);
        (end - from[0].max(from[1])).max(0.0)
    };
    let both = common([one.left(), other.left()], [one.width(), other.width()])
        * common([one.top(), other.top()], [one.height(), other.height()]);
    let all = one.width() * one.height() + other.width() * other.height() - both;
    both > all / 2.0
}

/// The areas to be used from now on, if others have been found than those that are known.
fn better(known: Areas, found: Areas, good: &GoodLines, is_empty: bool) -> Areas {
    if let (Some(before), Some(larger)) = (known.text, found.text)
        && grows(known.text, found.text)
    {
        // There is text around it that was not seen before.
        let name = outside(known.name.or(found.name), known.text);
        let text = beside(name, before, larger).or(known.text);
        return Areas { text, name, ..known };
    }
    // One line is enough against a box that is nearly the same: every look gives slightly different edges.
    let nearly = is_same(known.text, found.text) || good.are_there() && is_nearly(known.text, found.text);
    // A box that is empty while text stands somewhere else is not the right one, however good it was.
    let stays = nearly || (known.proven || good.protect()) && !is_empty;
    if stays {
        return Areas { name: known.name.or_else(|| outside(found.name, known.text)), ..known };
    }
    let name = found.name.or_else(|| outside(known.name, found.text));
    Areas { text: found.text, name, approved: false, proven: false }
}

/// Whether the other box holds all of the first one and clearly more.
pub(super) fn grows(one: Option<Area>, other: Option<Area>) -> bool {
    /// What no eye can see, in parts of the picture.
    const SAME: f32 = 0.02;

    let (Some(one), Some(other)) = (one, other) else { return false };
    let more = [
        one.left() - other.left(),
        one.top() - other.top(),
        (other.left() + other.width()) - (one.left() + one.width()),
        (other.top() + other.height()) - (one.top() + one.height()),
    ];
    more.iter().all(|edge| *edge > -SAME) && more.iter().any(|edge| *edge > SAME)
}

fn are_same(one: Areas, other: Areas) -> bool {
    let no_name = one.name.is_none() && other.name.is_none();
    is_same(one.text, other.text) && (no_name || is_same(one.name, other.name))
}

/// The name plate, unless it would be a part of the text box.
fn outside(name: Option<Area>, text: Option<Area>) -> Option<Area> {
    name.filter(|name| !text.is_some_and(|text| text.holds(*name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn areas(top: f32, height: f32, name: Option<f32>) -> Areas {
        let name = name.and_then(|top| Area::new(0.1, top, 0.2, 0.05).ok());
        Areas { text: Area::new(0.1, top, 0.8, height).ok(), name, ..Areas::default() }
    }

    #[test]
    fn a_box_that_has_proven_itself_only_moves_if_it_is_empty_or_too_small() {
        let good = GoodLines::default();
        let known = Areas { proven: true, ..areas(0.75, 0.2, None) };
        let above = areas(0.1, 0.2, None);
        assert_eq!(better(known, above, &good, false), known);
        assert_eq!(better(known, above, &good, true), above);
        // It is still proven if it grows, and it gets the plate that was missing.
        let larger = areas(0.7, 0.25, Some(0.6));
        assert_eq!(better(known, larger, &good, false), Areas { proven: true, ..larger });
        // The plate is no part of the text.
        let with_name = Areas { proven: true, ..areas(0.75, 0.2, Some(0.69)) };
        assert!(are_same(better(with_name, areas(0.6, 0.35, None), &good, false), with_name));
        assert!(are_same(better(with_name, areas(0.76, 0.18, None), &good, false), with_name));
    }
}
