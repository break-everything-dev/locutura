//! Everything that Windows and Linux do differently: taking pictures of a game's window, shortcuts that
//! work while the game has the keyboard, pressing "next", and staying out of the game's way.
//!
//! The rest of the program sees only what is in this file. Each system has a folder with the same
//! functions in it; a system that cannot do something says so with [`PlatformError::NotHere`] and a
//! sentence that people understand.

use locutura_core::{Area, Picture};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A window that can be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// What the system calls the window. Only valid while the window exists.
    pub id: u64,
    /// What its title bar says.
    pub title: String,
    /// The file name of the program it belongs to, without the folder.
    pub program: String,
    /// The number of the process, to tell two windows of one program apart.
    pub process: u32,
}

/// What came of taking a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The picture is new.
    New,
    /// The game has not drawn anything since the last picture, which is left as it was. This has to be
    /// cheap: it is what happens most of the time.
    Same,
    /// The window is minimised or not there for the moment.
    Hidden,
}

/// Takes pictures of one window.
pub trait Camera: Send {
    /// Width and height of the window's picture in pixels.
    fn size(&self) -> (u32, u32);

    /// Takes a picture of a part of the window. Only that part is copied from the graphics card.
    fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot, PlatformError>;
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
