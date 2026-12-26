use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use locutura_core::{Area, Picture};
use locutura_platform::{Camera, OnScreen, PlatformError, Shortcut, Shot, Target};
use locutura_testkit::{Playthrough, Truth};

use crate::world::{Key, Keys, Windows};

/// Tells the time of the game.
pub type Time = Arc<dyn Fn() -> Duration + Send + Sync>;

/// The made-up game as if it stood in a window. It is only drawn when somebody looks at it.
pub struct MadeUpGame {
    shared: Arc<Shared>,
}

struct Shared {
    time: Time,
    inside: Mutex<Inside>,
}

struct Inside {
    play: Playthrough,
    picture: Picture,
    truth: Option<Truth>,
    /// When there will be something else to see.
    stale_at: Option<Duration>,
    /// Counts the pictures.
    number: u64,
    size: (u32, u32),
    closed: bool,
    hidden: bool,
    /// Whether a menu is open on top of everything.
    covered: bool,
    /// Whether there is no text in the box.
    blank: bool,
    presses: u32,
    has_keyboard: bool,
    title: String,
    /// When which picture was taken for the first time: the number of the line, and of letters on it.
    seen: Vec<Sight>,
    /// The time that drawing has taken, which no real game would take from us.
    drawing: Duration,
}

/// A picture that was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sight {
    /// When.
    pub at: Duration,
    /// The number of the line in the story.
    pub beat: usize,
    /// How many letters were there.
    pub letters: usize,
}

impl MadeUpGame {
    /// The number of its window.
    pub const WINDOW: u64 = 7;

    /// A game that is being played from now on.
    pub fn new(play: Playthrough, size: (u32, u32), time: Time) -> Arc<Self> {
        let inside = Inside {
            play,
            picture: Picture::default(),
            truth: None,
            stale_at: Some(Duration::ZERO),
            number: 0,
            size,
            closed: false,
            hidden: false,
            covered: false,
            blank: false,
            presses: 0,
            has_keyboard: true,
            title: "The Last Lamp of Averley".to_owned(),
            seen: Vec::new(),
            drawing: Duration::ZERO,
        };
        Arc::new(Self { shared: Arc::new(Shared { time, inside: Mutex::new(inside) }) })
    }

    /// What is written on it at this moment.
    pub fn truth(&self) -> Truth {
        self.shared.now().truth.clone().unwrap_or_else(|| unreachable!("it has just been drawn"))
    }

    /// All pictures that were taken and on which there was something new.
    pub fn seen(&self) -> Vec<Sight> {
        self.shared.lock().seen.clone()
    }

    /// The time that drawing the game has taken so far.
    pub fn drawing(&self) -> Duration {
        self.shared.lock().drawing
    }

    /// The player presses "next".
    pub fn next(&self) {
        self.shared.press();
    }

    /// When the line began that is on the screen.
    pub fn line_began(&self) -> Duration {
        let inside = self.shared.now();
        let beat = inside.seen.last().map_or(0, |sight| sight.beat);
        inside
            .seen
            .iter()
            .rev()
            .take_while(|sight| sight.beat == beat)
            .last()
            .map_or(Duration::ZERO, |it| it.at)
    }

    /// From now on the game does not go on by itself.
    pub fn stop(&self) {
        self.shared.lock().play.set_auto(None);
    }

    /// How often "next" was pressed by the reader.
    pub fn presses(&self) -> u32 {
        self.shared.lock().presses
    }

    /// Closes the window.
    pub fn close(&self) {
        self.shared.lock().closed = true;
    }

    /// Minimises the window or brings it back.
    pub fn hide(&self, hidden: bool) {
        self.shared.lock().hidden = hidden;
    }

    /// Opens a menu on top of the game, or closes it. There is no text on it.
    pub fn cover(&self, covered: bool) {
        let mut inside = self.shared.lock();
        (inside.covered, inside.truth) = (covered, None);
    }

    /// Leaves the text box empty, whatever else is on the picture.
    pub fn blank(&self, blank: bool) {
        let mut inside = self.shared.lock();
        (inside.blank, inside.truth) = (blank, None);
    }

    /// Gives the window another size.
    pub fn resize(&self, width: u32, height: u32) {
        let mut inside = self.shared.lock();
        (inside.size, inside.truth) = ((width, height), None);
    }

    /// Gives the keyboard to the game or to another window.
    pub fn focus(&self, has_keyboard: bool) {
        self.shared.lock().has_keyboard = has_keyboard;
    }

    /// Writes something else into the title bar.
    pub fn rename(&self, title: &str) {
        title.clone_into(&mut self.shared.lock().title);
    }

    fn target(&self) -> Target {
        let title = self.shared.lock().title.clone();
        Target { id: Self::WINDOW, title, program: "lamp.exe".to_owned(), process: 1 }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The game, drawn as it is now.
    fn now(&self) -> MutexGuard<'_, Inside> {
        let now = (self.time)();
        let mut guard = self.lock();
        let inside = &mut *guard;
        if inside.truth.is_none() || inside.stale_at.is_some_and(|at| at <= now) {
            let begun = Instant::now();
            inside.picture.reset(inside.size.0, inside.size.1);
            let mut truth = inside.play.draw(now, &mut inside.picture);
            if inside.covered || inside.blank {
                if inside.covered {
                    inside.picture.reset(inside.size.0, inside.size.1);
                }
                (truth.text, truth.lines, truth.plate) = (String::new(), Vec::new(), None);
            }
            inside.drawing += begun.elapsed();
            let sight = Sight { at: now, beat: truth.beat, letters: truth.text.chars().count() };
            if inside.seen.last().is_none_or(|last| (last.beat, last.letters) != (sight.beat, sight.letters))
            {
                inside.seen.push(sight);
            }
            inside.truth = Some(truth);
            inside.stale_at = inside.play.next_change(now);
            inside.number += 1;
        }
        guard
    }

    fn press(&self) {
        let now = (self.time)();
        let mut inside = self.lock();
        inside.play.press_next(now);
        inside.stale_at = Some(now);
    }
}

impl Windows for MadeUpGame {
    fn targets(&self) -> Result<Vec<Target>, PlatformError> {
        Ok(vec![self.target()])
    }

    fn open(&self, _: &Target) -> Result<Box<dyn Camera>, PlatformError> {
        Ok(Box::new(Eye { shared: self.shared.clone(), known: Vec::new() }))
    }

    fn press_next(&self, _: &Target) -> Result<bool, PlatformError> {
        if !self.shared.lock().has_keyboard {
            return Ok(false);
        }
        self.shared.press();
        self.shared.lock().presses += 1;
        Ok(true)
    }

    fn place(&self, _: &Target) -> Result<OnScreen, PlatformError> {
        let (width, height) = self.shared.lock().size;
        Ok(OnScreen { left: 0, top: 0, width, height })
    }

    fn listen(&self, _: &[(Shortcut, Key)], _: Sender<Key>) -> (Keys, Vec<String>) {
        (Box::new(()), Vec::new())
    }
}

/// A camera on the game.
struct Eye {
    shared: Arc<Shared>,
    /// Which picture was handed out last for which area.
    known: Vec<(Area, u64)>,
}

impl Camera for Eye {
    fn forget(&mut self) {
        self.known.clear();
    }

    fn size(&self) -> (u32, u32) {
        self.shared.lock().size
    }

    fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot, PlatformError> {
        let game = self.shared.now();
        if game.closed {
            return Err(PlatformError::Closed);
        }
        if game.hidden {
            return Ok(Shot::Hidden);
        }
        if self.known.contains(&(area, game.number)) {
            return Ok(Shot::Same);
        }
        self.known.retain(|(known, _)| *known != area);
        self.known.push((area, game.number));
        *into = game.picture.part(area.in_pixels(game.picture.width(), game.picture.height()));
        Ok(Shot::New)
    }
}
