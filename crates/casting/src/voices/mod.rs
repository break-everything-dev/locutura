//! From what is known about somebody to the voice that suits them.
//!
//! ```text
//! Character ──► Wish ──► the voice that misses it least ──► VoiceChoice
//!            (clues)     and that nobody near them has
//! ```

mod assign;
mod clues;
mod fit;
mod recast;
mod wish;

pub use assign::{cast, welcome};
pub use clues::says_something;
pub use recast::recast;
pub use wish::{Register, Wish};

/// How much somebody matters, for [`locutura_core::Character::weight`]. From 100 on nobody
/// shares a voice with them, and the more they matter, the more it counts how well a voice is understood.
pub mod weight {
    /// Whoever tells the story, and is heard more than anybody in it.
    pub const NARRATOR: u32 = 200;
    /// Whose story it is.
    pub const PROTAGONIST: u32 = 100;
    /// One of those whom it is about.
    pub const MAIN: u32 = 80;
    /// Somebody who appears again and again.
    pub const SIDE: u32 = 40;
    /// Somebody with a line or two.
    pub const MINOR: u32 = 10;
    /// Somebody of whom no source has heard.
    pub const NEWCOMER: u32 = 5;
}
