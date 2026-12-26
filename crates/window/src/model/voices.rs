//! How voices are described, and the list from which one can be chosen.

use locutura_core::{Accent, AgeGroup, Gender, VoiceCard, VoiceChoice};
use serde::Serialize;

use super::known::Known;
use super::words::capital;

/// Whom somebody sounds like, as it stands in a sentence.
pub const fn person(gender: Gender, age: AgeGroup) -> &'static str {
    use AgeGroup::{Child, Middle, Old, Teen, Young};
    match (gender, age) {
        (Gender::Female, Child) => "a girl",
        (Gender::Female, Teen) => "a teenage girl",
        (Gender::Female, Young) => "a young woman",
        (Gender::Female, Middle) => "a middle-aged woman",
        (Gender::Female, Old) => "an old woman",
        (Gender::Male, Child) => "a boy",
        (Gender::Male, Teen) => "a teenage boy",
        (Gender::Male, Young) => "a young man",
        (Gender::Male, Middle) => "a middle-aged man",
        (Gender::Male, Old) => "an old man",
        (Gender::Unknown, Child) => "a child",
        (Gender::Unknown, Teen) => "a teenager",
        (Gender::Unknown, Young) => "a young person",
        (Gender::Unknown, Middle) => "a middle-aged person",
        (Gender::Unknown, Old) => "an old person",
    }
}

/// "British English" for `en-GB`; tags that we have no words for stay as they are.
pub fn accent(accent: &Accent) -> &str {
    match accent.0.as_str() {
        "en-GB" => "British English",
        "en-US" => "American English",
        "en-AU" => "Australian English",
        "en-IN" => "Indian English",
        "en-IE" => "Irish English",
        "en-CA" => "Canadian English",
        "en-NZ" => "New Zealand English",
        "en-ZA" => "South African English",
        "en-GB-SCT" | "en-SCT" => "Scottish English",
        "en" => "English",
        other => other,
    }
}

/// "a young woman, British English".
fn portrait(card: &VoiceCard) -> String {
    let who = person(card.gender, card.age);
    if card.accent.0.is_empty() { who.to_owned() } else { format!("{who}, {}", accent(&card.accent)) }
}

/// The voice that somebody has, as it is shown on the panel and on their sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Voice {
    /// Whether there is one.
    pub here: bool,
    /// Its name.
    pub name: String,
    /// What it is like.
    pub words: String,
    /// Both in one line: "Emma, a young woman, British English".
    pub summary: String,
    /// Whether the player has chosen it.
    pub kept: bool,
    /// Semitones up or down.
    pub shift: f32,
    /// The same as words.
    pub shift_words: String,
    /// Faster or slower than everybody else.
    pub pace: f32,
    /// The same as words.
    pub pace_words: String,
}

/// The voice behind a choice.
pub fn voice(known: &Known, choice: Option<&VoiceChoice>) -> Voice {
    let Some(choice) = choice else {
        return Voice {
            name: "No voice yet".into(),
            summary: "No voice yet".into(),
            words: "They get one the first time they speak.".into(),
            pace: 1.0,
            ..Voice::default()
        };
    };
    let card = known.card(&choice.engine, &choice.voice);
    let name = card.map_or_else(|| capital(&choice.voice), |card| card.name.clone());
    Voice {
        here: true,
        summary: card.map_or_else(|| name.clone(), |card| format!("{name}, {}", portrait(card))),
        words: card.map(|card| capital(&portrait(card))).unwrap_or_default(),
        name,
        kept: choice.chosen_by_player,
        shift: choice.shift,
        shift_words: shift(choice.shift).to_owned(),
        pace: choice.pace,
        pace_words: pace(choice.pace).to_owned(),
    }
}

fn shift(semitones: f32) -> &'static str {
    match semitones {
        s if s <= -1.75 => "much deeper",
        s if s <= -0.25 => "a little deeper",
        s if s < 0.25 => "as it is",
        s if s < 1.75 => "a little higher",
        _ => "much higher",
    }
}

fn pace(factor: f32) -> &'static str {
    match factor {
        f if f <= 0.87 => "much slower",
        f if f <= 0.98 => "a little slower",
        f if f < 1.02 => "as everybody",
        f if f < 1.13 => "a little faster",
        _ => "much faster",
    }
}

/// How far the pitch of a voice may be moved, in semitones. More, and it no longer sounds like a person.
pub const SHIFTS: std::ops::RangeInclusive<f32> = -3.0..=3.0;
/// How much faster or slower than the others somebody may speak.
pub const PACES: std::ops::RangeInclusive<f32> = 0.75..=1.25;

/// Which voices of an engine are listed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    /// All of them.
    #[default]
    All,
    /// Women and girls.
    Women,
    /// Men and boys.
    Men,
}

impl Sort {
    /// From the name that the page uses; all of them if it is none.
    pub fn named(name: &str) -> Self {
        match name {
            "women" => Self::Women,
            "men" => Self::Men,
            _ => Self::All,
        }
    }

    const fn has(self, gender: Gender) -> bool {
        match self {
            Self::All => true,
            Self::Women => matches!(gender, Gender::Female),
            Self::Men => matches!(gender, Gender::Male),
        }
    }
}

/// A voice in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The voice's id.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What it is like.
    pub words: String,
    /// Whether it is the one that is in use.
    pub chosen: bool,
}

/// The voices of an engine, those that are understood best first.
pub fn rows(cards: &[VoiceCard], sort: Sort, chosen: Option<&str>) -> Vec<Row> {
    let mut cards: Vec<_> = cards.iter().filter(|card| sort.has(card.gender)).collect();
    cards.sort_by(|one, other| other.quality.total_cmp(&one.quality).then_with(|| one.name.cmp(&other.name)));
    let row = |card: &VoiceCard| Row {
        key: card.id.clone(),
        name: card.name.clone(),
        words: capital(&portrait(card)),
        chosen: chosen == Some(&card.id),
    };
    cards.into_iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, gender: Gender, quality: f32) -> VoiceCard {
        VoiceCard {
            id: id.into(),
            name: capital(id),
            gender,
            age: AgeGroup::Young,
            accent: Accent("en-GB".into()),
            pitch_hz: 200.0,
            liveliness: 3.0,
            brightness: 0.5,
            pace: 1.0,
            quality,
            alike: Vec::new(),
        }
    }

    #[test]
    fn a_voice_is_described_as_a_person() {
        assert_eq!(portrait(&card("emma", Gender::Female, 1.0)), "a young woman, British English");
    }

    #[test]
    fn the_best_voices_come_first_and_can_be_narrowed_down() {
        let cards = [
            card("ada", Gender::Female, 0.5),
            card("ben", Gender::Male, 0.9),
            card("cleo", Gender::Female, 0.9),
        ];
        let keys = |sort| rows(&cards, sort, None).into_iter().map(|row| row.key).collect::<Vec<_>>();
        assert_eq!(keys(Sort::All), ["ben", "cleo", "ada"]);
        assert_eq!(keys(Sort::named("women")), ["cleo", "ada"]);
        assert_eq!(keys(Sort::named("men")), ["ben"]);
    }

    #[test]
    fn a_voice_of_an_engine_that_is_gone_still_has_a_name() {
        let choice = VoiceChoice {
            engine: "gone".into(),
            voice: "emma".into(),
            shift: -0.5,
            pace: 1.0,
            chosen_by_player: true,
        };
        let voice = voice(&Known::default(), Some(&choice));
        assert_eq!((voice.name.as_str(), voice.shift_words.as_str()), ("Emma", "a little deeper"));
        assert!(voice.kept);
    }
}
