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
    /// Voices of the same engine that people take for this one, by their ids. They should not meet in one
    /// game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alike: Vec<String>,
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

/// The voices that somebody has been given: one for each engine that has ever spoken for them.
///
/// Whoever tries another engine and comes back finds everybody sounding as before.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<VoiceChoice>", into = "Vec<VoiceChoice>")]
pub struct Voices(Vec<VoiceChoice>);

impl Voices {
    /// The voice on that engine.
    pub fn on(&self, engine: &str) -> Option<&VoiceChoice> {
        self.0.iter().find(|choice| choice.engine == engine)
    }

    /// Gives a voice, in place of the one on the same engine. The voices on other engines stay.
    pub fn give(&mut self, choice: VoiceChoice) {
        match self.0.iter_mut().find(|known| known.engine == choice.engine) {
            Some(known) => *known = choice,
            None => self.0.push(choice),
        }
    }

    /// Takes the voice on that engine away, so that a new one can be found.
    pub fn take(&mut self, engine: &str) -> Option<VoiceChoice> {
        let place = self.0.iter().position(|choice| choice.engine == engine)?;
        Some(self.0.remove(place))
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = &VoiceChoice> {
        self.0.iter()
    }

    /// Whether there is none on any engine.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A file may name an engine twice. The last word counts.
impl From<Vec<VoiceChoice>> for Voices {
    fn from(choices: Vec<VoiceChoice>) -> Self {
        let mut voices = Self::default();
        for choice in choices {
            voices.give(choice);
        }
        voices
    }
}

impl From<Voices> for Vec<VoiceChoice> {
    fn from(voices: Voices) -> Self {
        voices.0
    }
}

/// What a voice should be instead of what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wanted {
    /// Just another one that suits as well.
    Another,
    /// A woman's or a girl's.
    Woman,
    /// A man's or a boy's.
    Man,
    /// One age group younger.
    Younger,
    /// One age group older.
    Older,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(engine: &str, voice: &str) -> VoiceChoice {
        VoiceChoice {
            engine: engine.into(),
            voice: voice.into(),
            shift: 0.0,
            pace: 1.0,
            chosen_by_player: false,
        }
    }

    #[test]
    fn another_engine_does_not_take_the_voice_of_the_first_away() {
        let mut voices = Voices::default();
        voices.give(choice("harp", "ada"));
        voices.give(choice("flute", "bo"));
        voices.give(choice("harp", "cleo"));
        assert_eq!(voices.on("harp"), Some(&choice("harp", "cleo")));
        assert_eq!(voices.on("flute"), Some(&choice("flute", "bo")));
        assert_eq!(voices.iter().count(), 2);
        assert_eq!(voices.take("harp"), Some(choice("harp", "cleo")));
        assert_eq!(voices.on("harp"), None);
    }

    #[test]
    fn of_two_voices_on_one_engine_the_last_counts() {
        let voices = Voices::from(vec![choice("harp", "ada"), choice("harp", "bo")]);
        assert_eq!(Vec::from(voices), [choice("harp", "bo")]);
    }
}
