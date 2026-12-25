//! From words to sound: how a text is pronounced, and the engines that say it.
//!
//! ```text
//! Line ──► spoken ──► sounds ──► engine ──► trim ──► samples
//!          (numbers,  (only for             (silence, loudness)
//!          noises)    Chotu)
//! ```

mod catalogue;
mod engine;
mod engines;
mod sounds;
mod spoken;
mod voices;

pub use catalogue::{EngineInfo, ModelFile, catalogue, open};
pub use engine::{Engine, Line, SpeechError};
