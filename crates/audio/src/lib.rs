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
//!
//! Where the sound goes in the end is an [`Output`]: a [`Loudspeaker`], or [`Silence`] on a machine that
//! has none.

mod feed;
mod loudspeaker;
mod mixer;
mod resample;
mod shift;
mod silence;
mod stretch;

pub use feed::{Feed, Piece};
pub use loudspeaker::{AudioError, Loudspeaker, devices};
pub use mixer::{Controls, Mixer, Sounding, mixer};
pub use silence::Silence;

/// Somewhere that sound can be played.
pub trait Output {
    /// Where the sound goes in.
    fn feed(&self) -> &Feed;

    /// Whether it has gone, for instance because headphones were unplugged. Open another one.
    fn is_broken(&self) -> bool;

    /// Lets it sleep while there is nothing to say for a longer time.
    fn rest(&self) -> Result<(), AudioError>;

    /// Wakes it up again. Costs a few hundredths of a second, so do it when a line begins to appear.
    fn wake(&self) -> Result<(), AudioError>;
}
