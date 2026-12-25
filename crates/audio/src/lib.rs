//! Loudspeakers, a pace that can be changed at once, and fading out.
//!
//! The voice thread pushes sound into a [`Feed`] as fast as it can make it. The sound card takes it
//! out through a [`Mixer`], which is where everything happens that has to be heard immediately: the
//! pace, the volume, silence when the player goes on.
//!
//! ```text
//! voice thread                              callback of the sound card
//! Feed ─► Shifter ─► ring of samples ─►  Stretch ─► volume and fades ─► loudspeaker
//!                    ring of marks   ─►  Sounding: started, ended
//! ```
//!
//! The callback never waits, never allocates and never takes a lock.

mod feed;
mod loudspeaker;
mod mixer;
mod resample;
mod shift;
mod stretch;

pub use feed::{Feed, Piece};
pub use loudspeaker::{AudioError, Loudspeaker, devices};
pub use mixer::{Controls, Mixer, Sounding, mixer};
