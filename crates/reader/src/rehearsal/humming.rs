use std::f32::consts::TAU;
use std::ops::ControlFlow;

use locutura_core::{Accent, AgeGroup, Gender, VoiceCard};
use locutura_speech::{Engine, Line, SpeechError};

use crate::world::{EngineCard, Speech};

/// An engine that hums every line for as long as it would take to say it: fifteen letters a second.
pub struct Humming;

const RATE: u32 = 24_000;
/// Letters in a second.
const PACE: f32 = 15.0;

impl Humming {
    /// The name of the engine.
    pub const ID: &'static str = "humming";

    fn cards() -> Vec<VoiceCard> {
        let card = |number: usize| {
            let gender = if number.is_multiple_of(2) { Gender::Female } else { Gender::Male };
            let ages = [AgeGroup::Young, AgeGroup::Middle, AgeGroup::Teen, AgeGroup::Old];
            VoiceCard {
                id: format!("hum-{number}"),
                name: format!("Hum {number}"),
                gender,
                age: ages[number / 2 % ages.len()],
                accent: Accent("en-US".to_owned()),
                pitch_hz: if gender == Gender::Female { 180.0 } else { 100.0 } + number as f32 * 4.0,
                liveliness: 3.0 + number as f32 * 0.3,
                brightness: number as f32 / 12.0,
                pace: 1.0,
                quality: 0.9,
                alike: Vec::new(),
            }
        };
        (0..12).map(card).collect()
    }
}

impl Speech for Humming {
    fn engines(&self) -> Vec<EngineCard> {
        vec![EngineCard {
            id: Self::ID.to_owned(),
            name: "Humming".to_owned(),
            summary: "Hums, for rehearsals.".to_owned(),
            voices: Self::cards(),
            needs: None,
        }]
    }

    fn open(&self, _: &str) -> Result<Box<dyn Engine>, SpeechError> {
        Ok(Box::new(Hum { cards: Self::cards() }))
    }
}

struct Hum {
    cards: Vec<VoiceCard>,
}

impl Engine for Hum {
    fn id(&self) -> &'static str {
        Humming::ID
    }

    fn sample_rate(&self) -> u32 {
        RATE
    }

    fn voices(&self) -> &[VoiceCard] {
        &self.cards
    }

    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Result<(), SpeechError> {
        let voice = self.cards.iter().find(|card| card.id == line.voice);
        let voice = voice.ok_or_else(|| SpeechError::NoSuchVoice {
            engine: "Humming".to_owned(),
            voice: line.voice.to_owned(),
        })?;
        let seconds = line.text.chars().count() as f32 / PACE / line.pace;
        let hum: Vec<f32> = (0..(seconds * RATE as f32) as usize)
            .map(|at| (at as f32 / RATE as f32 * voice.pitch_hz * TAU).sin() * 0.5)
            .collect();
        // In pieces of 80 ms, as real engines do it.
        let _ = hum.chunks(RATE as usize * 2 / 25).try_for_each(sound);
        Ok(())
    }
}
