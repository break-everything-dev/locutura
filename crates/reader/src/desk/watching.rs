//! The life of a window: chosen, read, minimised, closed.

use std::time::Duration;

use locutura_casting::StoreError;
use locutura_core::{Areas, Attribution, Follower, Moment, Pacing, PassageId, Profile, Settings};
use locutura_platform::{Camera, Target};
use locutura_sight::Glance;

use super::Desk;
use super::scenery::Scenery;
use super::search::Search;
use super::troubles::Place;
use crate::client::Question;
use crate::eyes::EyesOrder;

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
    /// When the picture was taken that shows the end of a clause for the first time, if nobody has said it yet.
    pub waiting_since: Option<Moment>,
    /// Whether there is something to choose from on the picture.
    pub has_choice: bool,
    /// "Next" is to be pressed.
    pub press: Option<PressNext>,
    /// How the picture looked from far away when it was last looked at.
    pub glance: Option<Glance>,
    /// Not before this moment is a picture described that nobody has asked about.
    pub describe_at: Moment,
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
        let search = (!profile.areas.approved).then(|| Search::new(now));
        Self {
            number,
            target,
            profile,
            follower: Follower::default(),
            attribution: Attribution::default(),
            pacing: Pacing::new(settings.reading.clone(), settings.speech.pace),
            scenery: Scenery::default(),
            search,
            searches_for_name: 0,
            box_rests: true,
            on_screen: None,
            last_passage: PassageId::default(),
            texts: 0,
            waiting_since: None,
            has_choice: false,
            press: None,
            glance: None,
            describe_at: Moment::default(),
        }
    }

    /// The next text is there.
    pub fn turn_to(&mut self, passage: PassageId) {
        (self.on_screen, self.last_passage, self.press) = (Some(passage), passage, None);
        self.has_choice = false;
        self.texts += 1;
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

    /// When something is due although nothing comes in.
    pub fn due(&self) -> Option<Moment> {
        let press = self.press.filter(|press| !press.under_way).map(|press| press.next);
        let own = [self.follower.due(), self.pacing.due(), self.scenery.due(), self.search_due(), press];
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
        if game.profile.areas == areas {
            return;
        }
        let before = std::mem::replace(&mut game.profile.areas, areas);
        if areas.approved {
            game.search = None;
        }
        self.look_at(before, areas);
        self.save_profile();
    }

    /// Has the eyes look somewhere else, if that is somewhere else.
    pub(super) fn look_at(&mut self, before: Areas, areas: Areas) {
        if before.text != areas.text {
            self.read_anew();
        }
        if (before.text, before.name) != (areas.text, areas.name) {
            self.order_eyes(EyesOrder::Areas(areas));
        }
    }

    /// Forgets the text. What was read in one place has nothing to do with what is read in another one.
    fn read_anew(&mut self) {
        let Some(game) = &mut self.game else { return };
        game.follower = Follower::default();
        game.pacing = Pacing::new(self.settings.reading.clone(), self.settings.speech.pace);
        (game.on_screen, game.last_passage, game.texts) = (None, PassageId::default(), 0);
        (game.press, game.waiting_since) = (None, None);
        self.mouth.hush();
        if self.paused {
            self.pause(true);
        }
    }

    pub(super) fn order_eyes(&self, order: EyesOrder) {
        // Without eyes, the program is about to end.
        let _ = self.ways.eyes.send(order);
    }
}
