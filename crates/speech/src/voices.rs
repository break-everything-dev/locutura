//! What the voices are like, as measured. See `docs/speech.md` for how.

use locutura_core::{Accent, AgeGroup, Gender, VoiceCard};
use serde::Deserialize;

/// Where all voices are brought to: as loud as speech on the radio, in decibels (LUFS).
const LOUDNESS: f32 = -19.0;

/// One line of a table in `data/voices`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Measured {
    pub(crate) id: String,
    name: String,
    gender: Gender,
    age: AgeGroup,
    pub(crate) accent: String,
    pitch_hz: f32,
    liveliness: f32,
    brightness_db: f32,
    words_per_minute: f32,
    loudness_db: f32,
    quality: f32,
    #[serde(default)]
    alike: Vec<String>,
    /// Of the file of the voice, if it has one of its own.
    #[serde(default)]
    pub(crate) sha256: String,
}

#[expect(clippy::expect_used, reason = "the tables are part of the program, and tests read them")]
pub(crate) fn table(json: &str) -> Vec<Measured> {
    serde_json::from_str(json).expect("a table of voices")
}

impl Measured {
    /// What the samples have to be multiplied with, so that nobody is louder than the others.
    pub(crate) fn gain(&self) -> f32 {
        10.0_f32.powf((LOUDNESS - self.loudness_db) / 20.0)
    }

    /// How many times the usual length a voice needs for the pace of the others.
    fn pace(&self, average: f32) -> f32 {
        self.words_per_minute / average
    }
}

/// The cards by which casting chooses.
pub(crate) fn cards(voices: &[Measured]) -> Vec<VoiceCard> {
    let brightness = || voices.iter().map(|voice| voice.brightness_db);
    let (dark, bright) = (brightness().fold(f32::MAX, f32::min), brightness().fold(f32::MIN, f32::max));
    let average = voices.iter().map(|voice| voice.words_per_minute).sum::<f32>() / voices.len() as f32;
    let card = |voice: &Measured| VoiceCard {
        id: voice.id.clone(),
        name: voice.name.clone(),
        gender: voice.gender,
        age: voice.age,
        accent: Accent(voice.accent.clone()),
        pitch_hz: voice.pitch_hz,
        liveliness: voice.liveliness,
        brightness: (voice.brightness_db - dark) / (bright - dark),
        pace: voice.pace(average),
        quality: voice.quality,
        alike: voice.alike.clone(),
    };
    voices.iter().map(card).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> [Vec<Measured>; 2] {
        [table(include_str!("../data/voices/phonon.json")), table(include_str!("../data/voices/chotu.json"))]
    }

    #[test]
    fn every_card_can_be_compared_with_the_others() {
        for voices in all() {
            let cards = cards(&voices);
            for card in &cards {
                assert!((0.0..=1.0).contains(&card.brightness) && (0.0..=1.0).contains(&card.quality));
                assert!(
                    (60.0..300.0).contains(&card.pitch_hz) && (0.6..1.4).contains(&card.pace),
                    "{card:?}"
                );
                assert_eq!(cards.iter().filter(|other| other.name == card.name).count(), 1);
            }
            assert!(cards.iter().any(|card| card.gender == Gender::Female));
            assert!(cards.iter().any(|card| card.gender == Gender::Male));
        }
    }

    #[test]
    fn quiet_voices_are_made_louder_and_loud_ones_softer() {
        for voice in all().concat() {
            assert!((0.5..2.5).contains(&voice.gain()), "{voice:?}");
        }
    }

    #[test]
    fn voices_that_are_alike_know_each_other() {
        let phonon = table(include_str!("../data/voices/phonon.json"));
        assert!(phonon.iter().filter(|voice| !voice.alike.is_empty()).count() > 10);
        for voice in &phonon {
            for other in &voice.alike {
                let other = phonon.iter().find(|one| one.id == *other).unwrap();
                assert!(other.alike.contains(&voice.id), "{} and {}", voice.name, other.name);
            }
        }
    }
}
