//! The rules of Locutura, without any input or output.
//!
//! Everything here is a plain function of what it is given. Nothing reads a clock, a file or the
//! screen: time comes in as a [`Moment`], text as a [`Look`]. That is what makes the hard part, saying
//! a line while a game is still typing it, testable down to the millisecond.
//!
//! The way through this crate:
//!
//! ```text
//! Look ──► Follower ──► Happening ──► Attribution ──► Utterance ──► Pacing ──► Order
//! (what is   (which words are          (who says it)               (how fast, and what is
//!  there)     certain, clause by                                    left out when the player
//!             clause)                                               goes on)
//! ```
//!
//! How they decide, with measurements, is in `docs/following.md`.

mod area;
mod attribution;
mod change;
mod character;
mod echoes;
mod explained;
mod follower;
mod look;
mod pacing;
mod picture;
mod profile;
mod settings;
mod text;
mod time;
mod utterance;
mod voice;

pub use area::{Area, AreaError, PixelArea};
pub use attribution::{Attributed, Attribution};
pub use change::{Change, NARRATOR, change, pronounce};
pub use character::{AgeGroup, Basis, Character, CharacterId, Fact, Gender};
pub use echoes::Echoes;
pub use explained::{EXPLAINED, Explained, explain};
pub use follower::Follower;
pub use look::{Look, SeenLine, SeenWord};
pub use pacing::{Order, Pacing, Ticket};
pub use picture::{PIXEL, Picture};
pub use profile::{Areas, Profile, Pronunciation, Source, VoiceActing};
pub use settings::{
    Assistant, AssistantKind, Describe, LETTERS, OnNext, PACES, Reading, Scene, Settings, Shortcuts, Speech,
    Theme, WindowSettings,
};
pub use time::Moment;
pub use utterance::{Happening, Kind, PassageId, Speaker, Utterance};
pub use voice::{Accent, VoiceCard, VoiceChoice, Voices, Wanted};
