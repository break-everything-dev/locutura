//! From looks to orders.

use std::time::Duration;

use locutura_core::{Happening, Kind, Look, OnNext, Order, PassageId, Speaker, Utterance};
use locutura_protocol::News;

use super::Desk;
use super::speaking::name_of;
use super::troubles::Place;
use super::watching::PressNext;
use crate::eyes::EyesNews;
use crate::guard::guarded;
use crate::sound::SoundOrder;

/// So long the box has to be empty before the game is taken to wait for the player.
pub(super) const EMPTY: Duration = Duration::from_millis(600);

impl Desk {
    pub(super) fn see(&mut self, news: EyesNews) {
        match news {
            EyesNews::Look(look) => self.read(&look),
            EyesNews::Trouble(trouble) => {
                if trouble.is_some() {
                    self.doubt_text_box();
                }
                self.troubles.set(Place::Window, trouble);
            }
            EyesNews::Wider(area) => {
                // What a person has drawn meanwhile counts more.
                if let Some(game) = self.game.as_mut().filter(|game| !game.areas().approved) {
                    game.profile.areas.text = Some(area);
                    self.save_profile();
                }
            }
            EyesNews::Resized => {
                if let Some(game) = &mut self.game {
                    game.echoes.disturb();
                }
            }
            EyesNews::Closed => {
                tracing::info!("the window has been closed");
                self.leave();
            }
        }
    }

    fn read(&mut self, look: &Look) {
        let Some(game) = &mut self.game else { return };
        let rests = look.still || look.is_empty();
        let was_empty = game.empty_since.is_some();
        game.empty_since = look.is_empty().then(|| game.empty_since.unwrap_or(self.now));
        if look.is_empty() && game.has_shown_text() {
            // Between two lines it is empty for a moment. If it stays so, there may be something to choose, which
            // nobody has looked for while the line was there.
            if !was_empty {
                game.scenery.box_moves();
            }
            game.scenery.box_rests(self.now + EMPTY);
        } else if rests {
            game.scenery.box_rests(self.now);
        } else {
            game.scenery.box_moves();
        }
        game.box_rests = rests;
        let happenings = game.follower.look(look);
        if !rests {
            // Somebody will speak in a moment, and the sound card needs a moment as well.
            self.wake_loudspeaker();
        }
        self.take_in(&happenings);
    }

    /// Only time can tell that a text is complete.
    pub(super) fn wait_for_text(&mut self) {
        let now = self.now;
        if let Some(game) = &mut self.game
            && game.follower.due().is_some_and(|due| due <= now)
        {
            let happenings = game.follower.unchanged(now);
            self.take_in(&happenings);
        }
    }

    fn take_in(&mut self, happenings: &[Happening]) {
        for happening in happenings {
            let Some(game) = &mut self.game else { return };
            if game.found.is_some() && matches!(happening, Happening::Began { .. }) {
                // This line is read again in the right place.
                break;
            }
            let heard = matches!(happening, Happening::Gone { passage }
                if self.settings.reading.on_next == OnNext::FinishAll || game.pacing.has_said(*passage));
            let is_proven = game.note_line(happening);
            let grows = game.is_complete && matches!(happening, Happening::Clause { .. });
            game.is_complete = matches!(happening, Happening::Finished { .. });
            match happening {
                Happening::Began { passage, .. } => game.turn_to(*passage),
                Happening::Clause { since, text, .. } => {
                    game.introductions.listen(text);
                    if game.knows_its_letters() {
                        game.waiting_since = Some(*since);
                    }
                }
                Happening::Gone { .. } => (game.on_screen, game.press, game.unspoken) = (None, None, None),
                Happening::Finished { .. } => {}
            }
            game.pacing.happened(happening);
            let attributed = game.attribution.attribute(happening, &game.profile, &self.settings.reading);
            tracing::debug!(?happening, heard, "the text");
            if matches!(happening, Happening::Clause { .. }) {
                game.unspoken = attributed.unspoken;
            }
            let say = game.echoes.let_through(happening, attributed.utterances, heard, self.now);
            for utterance in say {
                game.pacing.add(utterance);
            }
            if let Some(newcomer) = attributed.newcomer {
                self.welcome(newcomer);
            }
            if let Some(somebody) = attributed.proven {
                self.remember(&somebody);
            }
            if grows {
                self.check_growing_text();
            }
            if is_proven {
                self.save_profile();
                self.tell_profile();
            }
        }
        if happenings.iter().any(|happening| matches!(happening, Happening::Gone { .. })) {
            self.move_box();
            self.check_empty_box();
        }
        if happenings.iter().any(|happening| matches!(happening, Happening::Began { .. })) {
            self.check_new_text();
        }
    }

    /// Has something said that does not stand in the text box: after the text that is there, or before the
    /// one that comes next.
    pub(super) fn add_aside(&mut self, kind: Kind, text: String) {
        let Some(game) = &mut self.game else { return };
        let passage = game.on_screen.unwrap_or(PassageId(game.last_passage.0 + 1));
        game.pacing.add(Utterance { passage, speaker: Speaker::Narrator, kind, text, ends_sentence: true });
    }

    /// Asks what is worth saying, and has it said.
    pub(super) fn give_orders(&mut self) {
        let progress =
            self.mouth.progress().and_then(|(open, heard)| Some((open.ticket?, open.length, heard)));
        let Some(game) = &mut self.game else { return self.speak() };
        if let Some((ticket, length, heard)) = progress {
            game.pacing.heard(ticket, heard);
            if let Some(length) = length {
                game.pacing.lasts(ticket, length);
            }
        }
        let mut waiting_since = game.waiting_since.take();
        for order in game.pacing.orders(self.now) {
            match order {
                Order::Say { ticket, utterance } => {
                    // Only who speaks into silence is waited for.
                    let since = waiting_since.take().filter(|_| self.mouth.is_empty());
                    self.mouth.say(ticket, utterance, since);
                }
                Order::Cut { ticket } => self.mouth.cut(ticket),
                Order::Pace { pace } => {
                    self.mouth.feed().inspect(|feed| feed.controls().set_pace(pace));
                }
                Order::Press { passage } => {
                    if let Some(game) = &mut self.game {
                        game.press = Some(PressNext { passage, next: self.now, under_way: false });
                    }
                }
                Order::LeftOut { passage } => tracing::debug!(passage = passage.0, "too late to be said"),
            }
        }
        self.speak();
        self.show_unspoken();
    }

    /// Whoever looks at the panel sees that "..." has been read, although nothing is heard.
    fn show_unspoken(&mut self) {
        let Some(game) = self.game.as_mut().filter(|_| self.mouth.is_empty()) else { return };
        if let Some(line) = game.unspoken.take() {
            let name = name_of(&line.speaker, Some(game));
            self.shown.rest(&line, &name);
        }
    }

    /// Presses "next" when the voice has finished and nothing on the picture asks the player to choose.
    pub(super) fn press_next(&mut self) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        if game.has_choice {
            // Whoever has to choose does so themselves.
            game.press = None;
        }
        let is_settled = game.scenery.is_settled();
        let Some(press) = &mut game.press else { return };
        if !is_settled || press.under_way || now < press.next || self.paused {
            return;
        }
        press.under_way = true;
        let (target, passage) = (game.target.clone(), press.passage);
        self.later(
            &self.ways.errands,
            move |ways| guarded(|| ways.world.windows.press_next(&target)).unwrap_or(Ok(false)),
            move |desk, pressed| desk.has_pressed(passage, pressed),
        );
    }

    fn has_pressed(&mut self, passage: PassageId, pressed: Result<bool, locutura_platform::PlatformError>) {
        let now = self.now;
        let Some(game) = &mut self.game else { return };
        match pressed {
            // The game has another window in front of it. The player will come back.
            Ok(false) => {
                if let Some(press) = game.press.as_mut().filter(|press| press.passage == passage) {
                    (press.next, press.under_way) = (now + super::watching::PRESS_AGAIN, false);
                }
            }
            Ok(true) => game.press = None,
            Err(error) => {
                game.press = None;
                self.troubles.set(Place::Settings, Some(error.to_string()));
            }
        }
    }

    pub(super) fn wake_loudspeaker(&mut self) {
        self.silent_since = None;
        if !self.awake && !self.paused {
            self.awake = true;
            self.order_sound(SoundOrder::Wake);
        }
    }

    pub(super) fn tell_profile(&mut self) {
        if let Some(id) = self.game.as_ref().map(|game| game.profile.id.clone()) {
            self.tell(&News::Profile { id });
        }
    }
}
