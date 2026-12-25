use serde::{Deserialize, Serialize};

use crate::{AgeGroup, Gender};

/// The way of speaking that a voice was brought up with, as a language tag such as `en-GB`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Accent(pub String);

/// What is known about a voice that an engine brings along. Casting chooses by these cards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceCard {
    /// The name by which the engine knows the voice.
    pub id: String,
    /// The name by which people know it.
    pub name: String,
    /// Whom it sounds like.
    pub gender: Gender,
    /// How old it sounds.
    pub age: AgeGroup,
    /// Language and region.
    pub accent: Accent,
    /// The middle of its pitch in hertz, measured.
    pub pitch_hz: f32,
    /// How far the pitch moves, in semitones, measured. Little sounds bored, much sounds lively.
    pub liveliness: f32,
    /// How bright it is compared with the other voices of the engine, from 0 (dark) to 1 (bright).
    pub brightness: f32,
    /// Its own pace compared with the average of the engine.
    pub pace: f32,
    /// How well it is understood and how clean it is, from 0 to 1. Poor ones are cast last.
    pub quality: f32,
}

/// The voice that somebody has been given. It has to be enough to sound the same after a restart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceChoice {
    /// The engine that speaks.
    pub engine: String,
    /// Which of its voices.
    pub voice: String,
    /// How far the pitch is moved, in semitones. Small, so that it still sounds like a person.
    #[serde(default)]
    pub shift: f32,
    /// How fast this one speaks compared with everybody else.
    #[serde(default = "usual_pace")]
    pub pace: f32,
    /// Whether the player has chosen the voice. What a person has chosen, no program changes.
    #[serde(default)]
    pub chosen_by_player: bool,
}

const fn usual_pace() -> f32 {
    1.0
}
