//! From words to sound: how a text is pronounced, and the engines that say it.

use std::ops::ControlFlow;

use locutura_core::{Pronunciation, VoiceCard};
use thiserror::Error;

/// A piece of text for an engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Line<'a> {
    /// The words, as they stand in the game.
    pub text: &'a str,
    /// The engine's name for the voice.
    pub voice: &'a str,
    /// How fast, 1 being the usual pace of the voice. For what is known before a line is spoken; what
    /// the player changes while it is heard is done by `locutura-audio`.
    pub pace: f32,
    /// Whether the voice falls at the end, as it does at the end of a sentence.
    pub ends_sentence: bool,
}

/// Something that can speak.
pub trait Engine: Send {
    /// The name by which settings and profiles know it.
    fn id(&self) -> &'static str;

    /// Samples in a second of its sound.
    fn sample_rate(&self) -> u32;

    /// The voices it has.
    fn voices(&self) -> &[VoiceCard];

    /// Makes a voice ready, so that its first line comes as soon as all others. To be called before it is
    /// needed; what the engine keeps for it takes some memory.
    fn prepare(&mut self, voice: &str) -> Result<(), SpeechError> {
        let _ = voice;
        Ok(())
    }

    /// Pronounces words like this from now on, in place of what it was told before.
    fn learn(&mut self, words: &[Pronunciation]) {
        let _ = words;
    }

    /// Says a line and hands over the sound as soon as there is some, one channel, from -1 to 1. If
    /// `sound` breaks, because the player has gone on, the engine stops as soon as it can.
    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Result<(), SpeechError>;
}

/// Why nothing was said.
#[derive(Debug, Error)]
pub enum SpeechError {
    /// Its files have not been fetched.
    #[error(
        "The voices of {0} are not on this computer yet. Fetch them in the settings or with `locutura download`."
    )]
    NotFetched(String),
    /// A voice of another version or of somebody else's profile.
    #[error("{engine} has no voice called “{voice}”. Choose another one for this character.")]
    NoSuchVoice {
        /// The engine that was asked.
        engine: String,
        /// The voice it does not have.
        voice: String,
    },
    /// The engine itself failed.
    #[error("{engine} could not speak: {why}")]
    Failed {
        /// The engine.
        engine: String,
        /// What it said.
        why: String,
    },
}
