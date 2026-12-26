//! The thread that looks at the text box.
//!
//! While the game types it looks about thirty times a second, otherwise about ten times. A look at a
//! window that has not changed takes a few microseconds, because the system says so itself.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use locutura_core::{Area, Areas, Look, Moment, Picture};
use locutura_platform::{Camera, PlatformError, Shot, Work};

use crate::clock::Clock;
use crate::desk::Message;
use crate::guard::{guarded, has_stumbled};
use crate::runner::yield_to_game;
use crate::scene::fingerprint;
use crate::world::{BoxReader, Failure, Sight};

/// Between two looks while the game types. Letters come every 10 to 50 ms, and nothing can be said before
/// a whole word is there.
const TYPING: Duration = Duration::from_millis(33);
/// Between two looks while nothing moves. A line begins with up to this delay, which nobody hears: its
/// first words take longer to be typed.
const RESTING: Duration = Duration::from_millis(100);
/// The game counts as typing until so long after the last news from the text box.
const LIVELY: Duration = Duration::from_millis(600);
/// Between two looks at a window that cannot be seen.
const HIDDEN: Duration = Duration::from_millis(500);
/// After something has gone wrong. The camera needs a moment to help itself.
const TROUBLE: Duration = Duration::from_secs(1);
/// How often to see whether the window is still there while there is nothing to read in it.
const IDLE: Duration = Duration::from_secs(1);
/// A window has its new size when it has kept it for this long.
const STAYS: Duration = Duration::from_millis(300);

/// What the eyes are told.
pub enum EyesOrder {
    /// Look at this window.
    Watch {
        /// Comes back with everything that is seen there.
        session: u64,
        /// A camera on the window.
        camera: Box<dyn Camera>,
        /// Where to look.
        areas: Areas,
        /// Whether to read with the small network.
        light: bool,
    },
    /// Read with the small network from now on, or with the large one.
    Light(bool),
    /// Look elsewhere in the same window.
    Areas(Areas),
    /// The files for reading have arrived.
    TryAgain,
    /// Take a picture of the whole window and give it to somebody, who must not take long.
    Photograph(Box<dyn FnOnce(Result<Photo, String>) + Send>),
    /// Stop looking.
    Leave,
}

/// What the eyes have to say.
#[derive(Debug, Clone, PartialEq)]
pub enum EyesNews {
    /// There is something new in the text box.
    Look(Look),
    /// Something stands in the way, or nothing does any more.
    Trouble(Option<String>),
    /// The text ran over the edges of the box that nobody has approved. This one is looked at now.
    Wider(Area),
    /// The window has another size.
    Resized,
    /// The window is gone.
    Closed,
}

/// A picture of the whole window.
#[derive(Debug, Clone)]
pub struct Photo {
    /// The picture.
    pub picture: Arc<Picture>,
    /// Two pictures with the same number are the same.
    pub number: u64,
}

/// Looks at one window after the other.
pub struct Eyes {
    sight: Arc<dyn Sight>,
    news: Sender<Message>,
    watching: Option<Watching>,
    due: Option<Moment>,
}

struct Watching {
    session: u64,
    camera: Box<dyn Camera>,
    areas: Areas,
    light: bool,
    reader: Option<Box<dyn BoxReader>>,
    text: Picture,
    name: Picture,
    whole: Arc<Picture>,
    /// The fingerprint of that picture, and how many different ones there were.
    looks: Option<u64>,
    number: u64,
    lively_until: Moment,
    /// The box to look at when the page turns. In the middle of a page all lines would seem to move.
    wider: Option<Area>,
    trouble: Option<String>,
    /// Whether the reader has not read anything yet.
    is_new: bool,
    /// Since when the window has this size, if the reader has learnt from another one.
    resized: Option<Moment>,
}

/// What came of a look.
enum Seen {
    News(Look),
    Nothing,
    /// There is no text box yet, or nobody who could read it.
    NoBox,
    Hidden,
    /// The window has another size, so the letters have to be learnt again.
    Resized,
}

impl Eyes {
    /// Eyes that are still closed.
    pub fn new(sight: Arc<dyn Sight>, news: Sender<Message>) -> Self {
        Self { sight, news, watching: None, due: None }
    }

    /// Follows orders and looks, until nobody can give orders any more.
    pub fn run(mut self, orders: &Receiver<EyesOrder>, clock: Clock) {
        yield_to_game(Work::Punctual);
        loop {
            let order = match self.due() {
                None => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(due) if self.is_lively(clock.now()) => {
                    // Windows wakes a thread that waits for a message only every 16 ms, but one that
                    // sleeps to the millisecond.
                    thread::sleep(due.since(clock.now()));
                    orders.try_recv().map_err(|error| match error {
                        TryRecvError::Empty => RecvTimeoutError::Timeout,
                        TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
                    })
                }
                Some(due) => orders.recv_deadline(clock.instant(due)),
            };
            match order {
                Ok(order) => self.obey(order, clock.now()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.due().is_some_and(|due| due <= clock.now()) {
                self.step(clock.now());
            }
        }
    }

    /// When to look next. Nothing if there is nothing to look at.
    pub const fn due(&self) -> Option<Moment> {
        self.due
    }

    /// Does what it is told.
    pub fn obey(&mut self, order: EyesOrder, now: Moment) {
        match order {
            EyesOrder::Watch { session, camera, areas, light } => {
                self.watching = Some(Watching::new(session, camera, areas, light));
                self.due = Some(now);
            }
            EyesOrder::Areas(areas) => {
                if let Some(watching) = &mut self.watching {
                    if (areas.text, areas.name) != (watching.areas.text, watching.areas.name) {
                        // What was learnt about the letters may come from the wrong place.
                        watching.reader = None;
                    }
                    watching.areas = areas;
                    // The pictures that we have are of other places, even if the game has not drawn since.
                    watching.camera.forget();
                    self.due = Some(now);
                }
            }
            EyesOrder::Light(light) => {
                if let Some(watching) = &mut self.watching {
                    (watching.light, watching.reader) = (light, None);
                    watching.camera.forget();
                }
            }
            EyesOrder::TryAgain => self.due = self.watching.as_ref().map(|_| now),
            EyesOrder::Photograph(whom) => {
                let photo = guarded(|| self.photograph()).unwrap_or_else(|| Err(has_stumbled("The camera")));
                guarded(|| whom(photo));
            }
            EyesOrder::Leave => (self.watching, self.due) = (None, None),
        }
    }

    /// Looks once.
    pub fn step(&mut self, now: Moment) {
        if guarded(|| self.look(now)).is_some() {
            return;
        }
        self.due = Some(now + TROUBLE);
        let Some(watching) = &mut self.watching else { return };
        let broken = watching.reader.take();
        guarded(|| drop(broken));
        // It is taken back with the first look that works.
        watching.trouble = Some(has_stumbled("The reading"));
        let news = EyesNews::Trouble(watching.trouble.clone());
        let _ = self.news.send(Message::Eyes(watching.session, news));
    }

    fn look(&mut self, now: Moment) {
        let Some(watching) = &mut self.watching else {
            self.due = None;
            return;
        };
        let session = watching.session;
        let tell = |news| {
            // If nobody listens, the program is about to end.
            let _ = self.news.send(Message::Eyes(session, news));
        };
        let (pause, trouble) = match watching.look(&*self.sight, now) {
            Ok(Seen::NoBox) => (IDLE, None),
            Ok(Seen::Resized) => {
                tell(EyesNews::Resized);
                (TYPING, None)
            }
            Ok(Seen::Hidden) => (HIDDEN, Some(MINIMISED.to_owned())),
            Ok(seen) => {
                if let Seen::News(look) = seen {
                    let page_turns = look.fresh_page || look.is_empty();
                    tell(EyesNews::Look(look));
                    if let Some(wider) = watching.wider.take_if(|_| page_turns) {
                        watching.areas.text = Some(wider);
                        tell(EyesNews::Wider(wider));
                    }
                }
                let pause = if watching.is_lively(now) { TYPING } else { RESTING };
                (pause, watching.reader.as_ref().and_then(|reader| reader.trouble()))
            }
            Err(failure) if is_closed(&failure) => return self.close(),
            Err(failure) => (TROUBLE, Some(failure.to_string())),
        };
        if trouble != watching.trouble {
            watching.trouble.clone_from(&trouble);
            tell(EyesNews::Trouble(trouble));
        }
        let reader_due = watching.reader.as_ref().and_then(|reader| reader.due());
        let next = now + pause;
        self.due = Some(reader_due.map_or(next, |due| due.max(now + Duration::from_millis(1)).min(next)));
    }

    /// The window has gone.
    fn close(&mut self) {
        if let Some(watching) = self.watching.take() {
            // If nobody listens, the program is about to end.
            let _ = self.news.send(Message::Eyes(watching.session, EyesNews::Closed));
        }
        self.due = None;
    }

    fn is_lively(&self, now: Moment) -> bool {
        self.watching.as_ref().is_some_and(|watching| watching.is_lively(now))
    }

    fn photograph(&mut self) -> Result<Photo, String> {
        let watching = self.watching.as_mut().ok_or("No game is being read.")?;
        // Somebody may still be looking at the last picture. Then they keep it and we get a copy.
        let shot = watching.camera.shoot(Area::WHOLE, Arc::make_mut(&mut watching.whole));
        if matches!(shot, Err(PlatformError::Closed)) {
            self.close();
        }
        let Some(watching) = &mut self.watching else { return Err(PlatformError::Closed.to_string()) };
        match shot.map_err(|error| error.to_string())? {
            Shot::New => {
                // Many games draw the same picture sixty times a second.
                let looks = fingerprint(&watching.whole);
                if watching.looks.replace(looks) != Some(looks) {
                    watching.number += 1;
                }
            }
            Shot::Same => {}
            Shot::Hidden => return Err(MINIMISED.to_owned()),
        }
        Ok(Photo { picture: Arc::clone(&watching.whole), number: watching.number })
    }
}

const MINIMISED: &str = "The window of the game is minimised. Bring it back, and the reading goes on.";

impl Watching {
    fn new(session: u64, camera: Box<dyn Camera>, areas: Areas, light: bool) -> Self {
        Self {
            session,
            camera,
            areas,
            light,
            reader: None,
            text: Picture::default(),
            name: Picture::default(),
            whole: Arc::default(),
            looks: None,
            number: 0,
            lively_until: Moment::default(),
            wider: None,
            trouble: None,
            is_new: true,
            resized: None,
        }
    }

    fn is_lively(&self, now: Moment) -> bool {
        now < self.lively_until
    }

    /// Looks at the text box.
    fn look(&mut self, sight: &dyn Sight, now: Moment) -> Result<Seen, Failure> {
        let Some(text) = self.areas.text else { return self.is_there() };
        if self.reader.is_none() {
            (self.reader, self.is_new) = (sight.box_reader(self.light)?, true);
        }
        let Some(reader) = &mut self.reader else { return self.is_there() };
        let size = (self.text.width(), self.text.height());
        let mut shots = [self.camera.shoot(text, &mut self.text)?, Shot::Same];
        if let Some(name) = self.areas.name {
            shots[1] = self.camera.shoot(name, &mut self.name)?;
        }
        if shots.contains(&Shot::Hidden) {
            return Ok(Seen::Hidden);
        }
        if !self.is_new && size != (self.text.width(), self.text.height()) {
            self.resized = Some(now);
        }
        if let Some(since) = self.resized {
            // Whoever pulls at the edge of a window gives it a hundred sizes.
            if now.since(since) < STAYS {
                return Ok(Seen::Nothing);
            }
            (self.reader, self.resized) = (None, None);
            self.camera.forget();
            return Ok(Seen::Resized);
        }
        if !shots.contains(&Shot::New) && reader.due().is_none_or(|due| due > now) {
            return Ok(Seen::Nothing);
        }
        let name = self.areas.name.map(|_| &self.name).filter(|name| !name.is_empty());
        let mut look = reader.look(&self.text, name, now)?;
        if let Some(look) = look.as_mut().filter(|_| std::mem::take(&mut self.is_new)) {
            // It is the first page for this reader, but perhaps not for those who follow the text.
            look.fresh_page = false;
        }
        if look.is_some() || reader.due().is_some_and(|due| due < now + RESTING) {
            self.lively_until = now + LIVELY;
        }
        let wider = reader.wider(text).filter(|_| !self.areas.approved);
        self.wider = wider.and_then(|wider| beside(self.areas.name, text, wider)).or(self.wider);
        Ok(look.map_or(Seen::Nothing, Seen::News))
    }

    /// Sees whether the window is still there, with a picture as small as can be.
    fn is_there(&mut self) -> Result<Seen, Failure> {
        let corner = Area::new(0.0, 0.0, 0.01, 0.01)?;
        let shot = self.camera.shoot(corner, &mut Picture::default())?;
        Ok(if shot == Shot::Hidden { Seen::Hidden } else { Seen::NoBox })
    }
}

/// The larger box without the name plate, which would be read as a part of the text. Nothing if no more is left
/// of it than there was.
pub fn beside(name: Option<Area>, text: Area, wider: Area) -> Option<Area> {
    let bottom = |area: Area| area.top() + area.height();
    let area = match name.filter(|name| wider.holds(*name) && !text.holds(*name)) {
        None => wider,
        // It grows on the other sides only.
        Some(name) => {
            let is_above = name.top() < text.top();
            let top = if is_above { text.top() } else { wider.top() };
            let end = if is_above { bottom(wider) } else { bottom(text) };
            Area::new(wider.left(), top, wider.width(), end - top).ok()?
        }
    };
    (area != text).then_some(area)
}

fn is_closed(failure: &Failure) -> bool {
    matches!(failure.downcast_ref(), Some(PlatformError::Closed))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_box_that_grows_leaves_the_name_plate_alone() {
        let area = |top: f32, height: f32| Area::new(0.1, top, 0.8, height).unwrap();
        let (text, name) = (area(0.75, 0.125), Area::new(0.1, 0.6875, 0.2, 0.0625).ok());
        let wider = area(0.625, 0.3125);
        assert_eq!(beside(None, text, wider), Some(wider));
        assert_eq!(beside(name, text, wider), Some(area(0.75, 0.1875)), "down, but not up");
        assert_eq!(beside(name, text, area(0.625, 0.25)), None, "there is nothing but the name");
        let below = Area::new(0.1, 0.9, 0.2, 0.05).ok();
        assert_eq!(beside(below, text, area(0.625, 0.375)), Some(area(0.625, 0.25)));
    }
}
