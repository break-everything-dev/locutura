//! What every engine can do.

use std::ops::ControlFlow;

use locutura_core::{Pronunciation, VoiceCard};
use locutura_onnx::OnnxError;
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

    /// How the words of this game are said. Takes the place of what was learnt before.
    fn learn(&mut self, _words: &[Pronunciation]) {}

    /// Makes a voice ready before somebody needs it, for instance when they are cast.
    fn prepare(&mut self, _voice: &str) -> Result<(), SpeechError> {
        Ok(())
    }

    /// Says a line and hands over the sound as soon as there is some, one channel, from -1 to 1, without
    /// silence at the beginning and the end. If `sound` breaks, because the player has gone on, the engine
    /// stops as soon as it can.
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
        "The voices of {0} are not on this computer yet. Fetch them in the settings or with `locutura fetch {0}`."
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
    /// Settings or a profile name an engine of another version, or of another system.
    #[error("There is no engine called “{0}” here. Choose another one in the settings.")]
    NoSuchEngine(String),
    /// The engine itself failed.
    #[error("{engine} could not speak: {why}")]
    Failed {
        /// The engine.
        engine: String,
        /// What it said.
        why: String,
    },
    /// One of its networks failed.
    #[error(transparent)]
    Network(#[from] OnnxError),
}
