//! The life of a window: chosen, read, minimised, closed.

use std::collections::HashSet;
use std::time::Duration;

use locutura_casting::{Introductions, StoreError};
use locutura_core::{
    Areas, Attribution, CharacterId, Echoes, Follower, Happening, Moment, Pacing, PassageId, Profile,
    Settings, Utterance,
};
use locutura_platform::{Camera, Target};
use locutura_sight::Glance;

use super::Desk;
use super::scenery::Scenery;
use super::search::Search;
use super::surroundings::{grows, is_nearly};
use super::troubles::Place;
use crate::client::Question;
use crate::eyes::EyesOrder;

/// Before anybody looks whether the text stands elsewhere. Many games clear the box for a moment between two
/// scenes.
pub(super) const PAUSE: Duration = Duration::from_secs(1);
/// How long to wait before "next" is pressed again, if the game did not have the keyboard.
pub(super) const PRESS_AGAIN: Duration = Duration::from_secs(1);

/// The window that is being read, and everything that is known about its text.
pub struct Game {
    /// Counts the windows that have been read.
    pub number: u64,
    pub target: Target,
    pub profile: Profile,
    pub follower: Follower,
    pub attribution: Attribution,
    pub pacing: Pacing,
    pub scenery: Scenery,
    /// The search for the text box, while there is one.
    pub search: Option<Search>,
    /// Where to look as soon as the line that is there has gone.
    pub found: Option<Elsewhere>,
    /// The whole picture is a page of text at the moment, and this is where it stands. The box of the profile
    /// counts again when it is over.
    pub page: Option<Areas>,
    /// How often an empty box was looked at without finding a better one.
    pub checks_in_vain: u32,
    /// How many different lines have been read well where we look now.
    pub good_lines: GoodLines,
    /// Those who are in the cast only for as long as this game is being read, because nobody knows yet whether
    /// they are anybody.
    pub strangers: HashSet<CharacterId>,
    /// What people in the game call each other.
    pub introductions: Introductions,
    /// Holds back lines that come back.
    pub echoes: Echoes,
    /// How often a name plate has been looked for after the text box had been found.
    pub searches_for_name: u32,
    /// Whether the text in the box is complete, or there is none.
    pub box_rests: bool,
    /// The text that is in the box.
    pub on_screen: Option<PassageId>,
    /// The last text that there was.
    pub last_passage: PassageId,
    /// Texts so far.
    texts: u32,
    /// Whether the text that is there seemed to be complete.
    pub is_complete: bool,
    /// Whether it went on after that.
    pub is_growing: bool,
    /// When the picture was taken that shows the end of a clause for the first time, if nobody has said it yet.
    pub waiting_since: Option<Moment>,
    /// Since when the box has been empty, if it is.
    pub empty_since: Option<Moment>,
    /// Whether there is something to choose from on the picture.
    pub has_choice: bool,
    /// A line that no voice can say, such as "...". It is shown when nothing is being said any more.
    pub unspoken: Option<Utterance>,
    /// "Next" is to be pressed.
    pub press: Option<PressNext>,
    /// How the picture looked from far away when it was last looked at.
    pub glance: Option<Glance>,
    /// Not before this moment is a picture described that nobody has asked about.
    pub describe_at: Moment,
}

/// Another place for the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Elsewhere {
    /// Another box, to be remembered.
    Box(Areas),
    /// A page of text, for as long as it is there.
    Page(Areas),
    /// The box of the profile, because the page is over.
    Back,
}

/// Lines that say that the text box is the right one.
#[derive(Debug, Default)]
pub struct GoodLines {
    count: u32,
    /// The words of the text that is there, and of the last one that counted.
    now: String,
    last: String,
}

impl GoodLines {
    /// So many protect the box from what else is found. One could be the title of the game.
    const PROTECT: u32 = 2;
    /// So many prove it.
    const PROVE: u32 = 3;
    /// Shorter ones prove nothing.
    const WORDS: usize = 3;

    /// Takes note of what happens to the text. Says whether the box has just been proven.
    fn note(&mut self, happening: &Happening) -> bool {
        match happening {
            Happening::Began { .. } => self.now.clear(),
            Happening::Clause { text, .. } => {
                self.now.push_str(text);
                self.now.push(' ');
            }
            Happening::Finished { .. } => {
                let has_letters = |word: &&str| word.chars().any(char::is_alphabetic);
                let is_line = self.now.split_whitespace().filter(has_letters).count() >= Self::WORDS;
                // A menu stays the same however often one comes back to it.
                if is_line && self.now != self.last {
                    self.last.clone_from(&self.now);
                    self.count += 1;
                    return self.count == Self::PROVE;
                }
            }
            Happening::Gone { .. } => {}
        }
        false
    }

    /// Whether anything has been read well there.
    pub const fn are_there(&self) -> bool {
        self.count > 0
    }

    /// Whether nothing that is found takes the place of this box any more.
    pub const fn protect(&self) -> bool {
        self.count >= Self::PROTECT
    }
}

/// That "next" is to be pressed.
#[derive(Debug, Clone, Copy)]
pub struct PressNext {
    pub passage: PassageId,
    pub next: Moment,
    pub under_way: bool,
}

impl Game {
    fn new(number: u64, target: Target, profile: Profile, settings: &Settings, now: Moment) -> Self {
        // Whatever is known is as good as anything, but the box may be empty because the text stands elsewhere.
        let search = if profile.areas.text.is_some() { Search::check(now + PAUSE) } else { Search::new(now) };
        Self {
            number,
            target,
            profile,
            follower: Follower::default(),
            attribution: Attribution::default(),
            pacing: Pacing::new(settings.reading.clone(), settings.speech.pace),
            scenery: Scenery::default(),
            search: Some(search),
            found: None,
            page: None,
            checks_in_vain: 0,
            good_lines: GoodLines::default(),
            strangers: HashSet::new(),
            introductions: Introductions::default(),
            echoes: Echoes::default(),
            searches_for_name: 0,
            box_rests: true,
            on_screen: None,
            last_passage: PassageId::default(),
            texts: 0,
            is_complete: false,
            is_growing: false,
            waiting_since: None,
            empty_since: None,
            has_choice: false,
            unspoken: None,
            press: None,
            glance: None,
            describe_at: Moment::default(),
        }
    }

    /// Where the text is read at the moment.
    pub fn areas(&self) -> Areas {
        self.page.unwrap_or(self.profile.areas)
    }

    /// The next text is there.
    pub fn turn_to(&mut self, passage: PassageId) {
        (self.on_screen, self.last_passage, self.press) = (Some(passage), passage, None);
        (self.has_choice, self.is_growing, self.unspoken) = (false, false, None);
        self.texts += 1;
    }

    /// Whether there has been any text since we began to look.
    pub const fn has_shown_text(&self) -> bool {
        self.texts > 0
    }

    /// Whether the letters of this game have been learnt. While that is going on, the first text comes late,
    /// and that says nothing about all the others.
    pub const fn knows_its_letters(&self) -> bool {
        self.texts > 1
    }

    /// When to look for the text box, or for a name plate, which waits until the game has typed its line.
    pub fn search_due(&self) -> Option<Moment> {
        let search = self.search.as_ref().filter(|_| self.box_rests || self.profile.areas.text.is_none());
        search.and_then(Search::due)
    }

    /// Takes note of what happens to the text in the box. Once enough lines have been read well, the box is
    /// kept, and nobody searches for another one. Says whether that has just happened.
    pub fn note_line(&mut self, happening: &Happening) -> bool {
        if self.page.is_some() {
            return false;
        }
        let is_new = self.good_lines.note(happening) && !self.profile.areas.are_kept();
        if is_new {
            self.profile.areas.proven = true;
            self.found = None;
            self.search.take_if(|search| !search.is_asked_for() && self.profile.areas.name.is_some());
        }
        is_new
    }

    /// When something is due although nothing comes in. `looks_around` is whether anybody looks at the
    /// surroundings. If not, they are never due, or the desk would wake up for them again and again.
    pub fn due(&self, looks_around: bool) -> Option<Moment> {
        let press = self.press.filter(|press| !press.under_way).map(|press| press.next);
        let scenery = self.scenery.due().filter(|_| looks_around);
        let own = [self.follower.due(), self.pacing.due(), scenery, self.search_due(), press];
        own.into_iter().flatten().min()
    }
}

impl Desk {
    /// Reads a window from now on, with that profile or the one that fits.
    pub(super) fn watch(&mut self, question: Question, id: u64, profile: Option<String>) {
        self.later(
            &self.ways.errands,
            move |ways| {
                let targets = ways.targets().map_err(|error| error.to_string())?;
                let target = targets
                    .into_iter()
                    .find(|target| target.id == id)
                    .ok_or("This window is not there any more. Look for it in the list again.")?;
                let camera = ways.world.windows.open(&target).map_err(|error| error.to_string())?;
                Ok((target, camera))
            },
            move |desk, opened: Result<_, String>| match opened {
                Err(why) => question.fail(why),
                Ok((target, camera)) => desk.open_profile(question, target, camera, profile),
            },
        );
    }

    fn open_profile(
        &self,
        question: Question,
        target: Target,
        camera: Box<dyn Camera>,
        wanted: Option<String>,
    ) {
        let window = target.clone();
        self.later(
            &self.ways.clerk,
            move |ways| ways.profile_for(&window, wanted.as_deref()),
            move |desk, profile: Result<Profile, StoreError>| match profile {
                Err(error) => question.fail(error),
                Ok(profile) => {
                    desk.begin(target, camera, profile);
                    question.done();
                }
            },
        );
    }

    fn begin(&mut self, target: Target, camera: Box<dyn Camera>, profile: Profile) {
        self.leave();
        self.games += 1;
        tracing::info!(number = self.games, "a window is being read");
        let game = Game::new(self.games, target, profile, &self.settings, self.now);
        let (session, areas) = (game.number, game.profile.areas);
        self.game = Some(game);
        if self.paused {
            self.pause(true);
        }
        self.cast();
        let light = self.settings.reading.light;
        self.order_eyes(EyesOrder::Watch { session, camera, areas, light });
        self.mouth.feed().inspect(|feed| feed.controls().set_pace(self.settings.speech.pace));
    }

    /// Stops reading the window.
    pub(super) fn leave(&mut self) {
        if self.game.take().is_some() {
            self.order_eyes(EyesOrder::Leave);
            self.mouth.hush();
            for place in [Place::Window, Place::Scene, Place::Profile] {
                self.troubles.set(place, None);
            }
        }
    }

    /// Reads these areas from now on, and remembers them.
    pub(super) fn use_areas(&mut self, areas: Areas) {
        let Some(game) = &mut self.game else { return };
        let looked_at = game.areas();
        game.page = None;
        let before = std::mem::replace(&mut game.profile.areas, areas);
        if areas.approved {
            (game.search, game.found) = (None, None);
        }
        if !is_nearly(before.text, areas.text) && !grows(before.text, areas.text) {
            game.good_lines = GoodLines::default();
        }
        self.look_at(looked_at, areas);
        if before != areas {
            self.save_profile();
        }
    }

    /// Has the eyes look somewhere else, if that is somewhere else. Whether another text stands there, or
    /// the same one that is being said, is seen by those who follow the text.
    pub(super) fn look_at(&mut self, before: Areas, areas: Areas) {
        if (before.text, before.name) == (areas.text, areas.name) {
            return;
        }
        if let Some(game) = &mut self.game {
            game.echoes.disturb();
        }
        self.order_eyes(EyesOrder::Areas(areas));
    }

    /// Uses what was found while a line was there. To be called when that has gone: whoever moves the box in
    /// the middle of a line reads the line again.
    pub(super) fn move_box(&mut self) {
        if let Some(game) = self.game.as_mut().filter(|game| game.found.is_some()) {
            // If the next line has begun already, that was read in the wrong place.
            game.follower.forget();
            self.look_elsewhere();
        }
    }

    /// Uses a larger box as soon as everything has been said that stands in the one that there is. The game adds
    /// line after line, so the text may never go, and what comes next would be outside.
    pub(super) fn enlarge_box(&mut self) {
        let Some(game) = &self.game else { return };
        let grows = match game.found {
            Some(Elsewhere::Page(_)) => true,
            Some(Elsewhere::Box(areas)) => grows(game.areas().text, areas.text),
            Some(Elsewhere::Back) | None => false,
        };
        if grows && game.is_complete && game.on_screen.is_some_and(|text| game.pacing.has_said(text)) {
            // Whoever follows the text sees that it goes on.
            self.look_elsewhere();
        }
    }

    fn look_elsewhere(&mut self) {
        let Some(found) = self.game.as_mut().and_then(|game| game.found.take()) else { return };
        match found {
            Elsewhere::Box(areas) => self.use_areas(areas),
            Elsewhere::Page(areas) => self.turn_page(Some(areas)),
            Elsewhere::Back => self.turn_page(None),
        }
    }

    /// Reads a page of text for as long as it is there, or goes back to the box.
    fn turn_page(&mut self, page: Option<Areas>) {
        let Some(game) = &mut self.game else { return };
        let before = game.areas();
        // It is as large as it will ever be, and nobody widens it.
        game.page = page.map(|areas| Areas { name: None, approved: true, ..areas });
        let now = game.areas();
        self.look_at(before, now);
    }

    pub(super) fn order_eyes(&self, order: EyesOrder) {
        // Without eyes, the program is about to end.
        let _ = self.ways.eyes.send(order);
    }
}
