//! Everything that Windows and Linux do differently: taking pictures of a game's window, shortcuts that
//! work while the game has the keyboard, pressing "next", and staying out of the game's way.
//!
//! The rest of the program sees only what is in this file. Each system has a folder with the same
//! functions in it; a system that cannot do something says so with [`PlatformError::NotHere`] and a
//! sentence that people understand.
//!
//! ```no_run
//! # fn main() -> Result<(), locutura_platform::PlatformError> {
//! use locutura_core::{Area, Picture};
//! use locutura_platform::{Shot, open, targets};
//!
//! let game = targets()?.remove(0);
//! let mut camera = open(&game)?;
//! let mut picture = Picture::default();
//! if camera.shoot(Area::WHOLE, &mut picture)? == Shot::New {
//!     // … there is something to look at.
//! }
//! # Ok(()) }
//! ```

mod delivered;
#[cfg(test)]
mod on_screen;
mod ranking;
mod shortcut;
#[cfg_attr(windows, path = "windows/mod.rs")]
#[cfg_attr(target_os = "linux", path = "linux/mod.rs")]
mod system;

use std::time::Duration;

use crossbeam_channel::Sender;
use locutura_core::{Area, Picture};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use shortcut::{Shortcut, ShortcutError};

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!(
    "Locutura runs on Windows and Linux. Another system needs a folder of its own beside those two."
);

/// A window that can be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// What the system calls the window. Only valid while the window exists.
    pub id: u64,
    /// What its title bar says.
    pub title: String,
    /// The file name of the program it belongs to, without the folder.
    pub program: String,
    /// The number of the process, to tell two windows of one program apart. 0 if the system does not say.
    pub process: u32,
}

/// A place on the screen, in real pixels, whatever scale the system applies to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnScreen {
    /// Distance from the left edge of the first screen. Below zero on a screen to the left of it.
    pub left: i32,
    /// Distance from its top edge.
    pub top: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

/// A window as somebody in front of the screen sees it.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The number of the process that has made it. 0 if the system does not say.
    pub process: u32,
    /// What its title bar says, or would say.
    pub title: String,
    /// Where it is, without its frame.
    pub place: OnScreen,
    /// Whether it has the keyboard.
    pub has_keyboard: bool,
}

/// What came of taking a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The picture is new.
    New,
    /// The game has not drawn anything since the last picture of this area, which is left as it was. This
    /// has to be cheap: it is what happens most of the time.
    Same,
    /// The window is minimised or not there for the moment, for instance because it is just being given
    /// another size.
    Hidden,
}

/// Takes pictures of one window: of what the game draws, without title bar and frame.
pub trait Camera: Send {
    /// Width and height of the window's picture in pixels.
    fn size(&self) -> (u32, u32);

    /// Takes a picture of a part of the window. Only that part is copied from the graphics card.
    ///
    /// Each area is remembered on its own (up to four of them), so several can be looked at in turn, each
    /// with a [`Picture`] of its own. [`PlatformError::Closed`] is final. After any other error the camera
    /// tries to help itself, and it is worth asking again a little later.
    fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot, PlatformError>;

    /// Hands out the next picture of every area as a new one, whether the game has drawn or not. For whoever
    /// has thrown the last ones away.
    fn forget(&mut self);
}

/// How far a thread steps back so that the game has the processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Has little to do but must do it in time, such as looking at the text box. Gives way to the game
    /// when both want to run, and still gets a fast core when there is one.
    Punctual,
    /// May take as long as it likes, such as looking at the whole picture. Also accepts slow cores that
    /// save power, and leaves the fast ones to the game.
    Background,
}

/// Why the system did not do what we wanted.
#[derive(Debug, Error)]
pub enum PlatformError {
    /// The window is gone. Not a fault: games end.
    #[error("The window has been closed.")]
    Closed,
    /// This system, or this version of it, cannot do that.
    #[error("{0}")]
    NotHere(String),
    /// Somebody else has the shortcut.
    #[error("Another program already uses the shortcut {0}. Choose another one in the settings.")]
    ShortcutTaken(String),
    /// The system refused.
    #[error("{what} did not work: {why}")]
    System {
        /// What was tried, as the beginning of a sentence.
        what: &'static str,
        /// What the system said.
        why: String,
    },
}

/// Prepares the program. To be called once, before anything else is done with windows, in every program
/// that has to do with them.
///
/// On Windows it says that we count in real pixels on every screen. Without that, Windows would tell us
/// sizes as they would be on a screen without scaling, and pictures would be cut in the wrong place.
pub fn set_up_process() -> Result<(), PlatformError> {
    system::set_up_process()
}

/// Puts something into the environment of this process, for libraries that take their orders from there. To be
/// called at the very beginning of a program: while there is a second thread, it changes nothing and says so.
pub fn put_in_environment(orders: &[(&str, &str)]) -> Result<(), PlatformError> {
    if !system::environment_is_ours() {
        return Err(PlatformError::System {
            what: "Preparing the environment of the program",
            why: "other threads are running already".to_owned(),
        });
    }
    for (name, value) in orders {
        // SAFETY: nobody else can be reading the environment, which has just been made sure of.
        #[expect(unsafe_code, reason = "there is no other way to reach a library that is opened later")]
        unsafe {
            std::env::set_var(name, value);
        }
    }
    Ok(())
}

/// The windows that could be read, the most likely games first. Windows of Locutura are left out.
///
/// What counts as likely is written down in `ranking.rs`.
pub fn targets() -> Result<Vec<Target>, PlatformError> {
    Ok(ranking::most_likely_first(system::candidates()?))
}

/// The window that has the keyboard, unless it is one of ours or none that could be read.
pub fn foreground() -> Result<Option<Target>, PlatformError> {
    let front = system::foreground()?;
    Ok(ranking::most_likely_first(front.into_iter().collect()).pop())
}

/// Opens a camera on a window.
///
/// While it is open, the system keeps a copy of what the window shows. That costs the graphics card a
/// little even if nobody looks, so a camera that is not needed for a while should be dropped.
pub fn open(target: &Target) -> Result<Box<dyn Camera>, PlatformError> {
    system::open(target)
}

/// Where on the screen the picture is that a camera would take of this window.
pub fn place(target: &Target) -> Result<OnScreen, PlatformError> {
    system::place(target)
}

/// All windows that are on the screen, from front to back, whoever they belong to and whatever they are for.
///
/// For tests: a program that is alive and content may still show nothing.
#[cfg(any(test, feature = "testing"))]
pub fn on_show() -> Result<Vec<Seen>, PlatformError> {
    system::on_show()
}

/// Presses a shortcut as a hand would, for tests.
#[cfg(any(test, feature = "testing"))]
pub fn press(shortcut: Shortcut) -> Result<(), PlatformError> {
    system::press(shortcut)
}

/// Clicks on a place on the screen, in real pixels, as a hand would, for tests.
#[cfg(any(test, feature = "testing"))]
pub fn click(left: i32, top: i32) -> Result<(), PlatformError> {
    system::click(left, top)
}

fn hidden() -> PlatformError {
    PlatformError::NotHere("The window is minimised, so it is nowhere on the screen.".to_owned())
}

/// The rights to something that only the current user may open, as Windows writes them down. Elsewhere the
/// mode of a file says the same.
#[cfg(windows)]
pub fn only_this_user() -> Result<String, PlatformError> {
    system::only_this_user()
}

/// Whether the pipe at whose other end we are was made by the current user.
#[cfg(windows)]
pub fn belongs_to_this_user(pipe: std::os::windows::io::BorrowedHandle<'_>) -> Result<bool, PlatformError> {
    system::belongs_to_this_user(pipe)
}

/// Closes the line to a client of a pipe, for both sides. Elsewhere a socket can do that itself.
#[cfg(windows)]
pub fn hang_up(pipe: std::os::windows::io::BorrowedHandle<'_>) -> Result<(), PlatformError> {
    system::hang_up(pipe)
}

/// Presses "next" (Enter) for the player. Returns whether it was pressed: it is not if another window has
/// the keyboard, because then the key would go there.
///
/// Takes about 40 milliseconds, as long as a quick finger. Many games only look now and then whether a
/// key is down, and would miss one that is shorter.
pub fn press_next(target: &Target) -> Result<bool, PlatformError> {
    system::press_next(target)
}

/// Lets the calling thread give way to the game.
pub fn step_back(work: Work) -> Result<(), PlatformError> {
    system::step_back(work)
}

/// How much time the processor has spent on this program so far, all cores together.
pub fn processor_time() -> Result<Duration, PlatformError> {
    system::processor_time()
}

/// How much memory this program takes up at the moment, in bytes.
pub fn memory_in_use() -> Result<u64, PlatformError> {
    system::memory_in_use()
}

/// Waits for shortcuts while any other program has the keyboard. For each press, what belongs to the
/// shortcut is sent to `pressed`.
///
/// The second value has a reason for each shortcut that could not be had; the others work all the same.
/// To change shortcuts, drop what was returned and listen anew.
pub fn listen<A: Clone + Send + 'static>(
    wanted: &[(Shortcut, A)],
    pressed: Sender<A>,
) -> (Listening, Vec<PlatformError>) {
    let (shortcuts, meanings): (Vec<_>, Vec<_>) = wanted.iter().cloned().unzip();
    let tell = move |number: usize| {
        if let Some(meaning) = meanings.get(number) {
            // If nobody receives any more, the program is about to end.
            let _ = pressed.send(meaning.clone());
        }
    };
    match system::listen(shortcuts, tell) {
        Ok((listening, refused)) => (Listening { _system: Some(listening) }, refused),
        Err(why) => (Listening { _system: None }, vec![why]),
    }
}

/// Shortcuts work as long as this exists.
#[must_use = "the shortcuts stop working when this is dropped"]
pub struct Listening {
    _system: Option<system::Listening>,
}
