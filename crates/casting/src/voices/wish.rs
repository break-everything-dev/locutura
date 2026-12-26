use locutura_core::{AgeGroup, Basis, Character, Gender};

use super::clues::{Clue, accent_in, clues_in};
use crate::names;

/// Whose voices come into question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Register {
    /// A woman's.
    Woman,
    /// A man's.
    Man,
    /// One between the two, for people who are neither, and for those who do not want to be recognised.
    Between,
    /// Nobody knows. Whichever stands apart most.
    Any,
}

/// How a voice ought to be, before anybody has looked at the voices that there are.
#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    /// Whose voice.
    pub register: Register,
    /// How old it should sound.
    pub age: AgeGroup,
    /// Semitones above what is usual for people like that.
    pub pitch: f32,
    /// Whether a word asks for that, such as "deep". Otherwise it is only there to tell people apart.
    pub pitch_by_word: bool,
    /// How much the melody moves, from -1 (hardly) to 1 (a lot).
    pub liveliness: f32,
    /// How fast, 1 being usual.
    pub pace: f32,
    /// From -1 (dark) to 1 (bright).
    pub brightness: f32,
    /// The beginning of a language tag, if something is known about it.
    pub accent: Option<&'static str>,
    /// Where all this comes from, one sentence for each conclusion.
    pub reasons: Vec<String>,
}

/// Pitch in semitones, liveliness, pace and brightness that come with an age.
const fn of_age(age: AgeGroup) -> [f32; 4] {
    match age {
        AgeGroup::Child => [0.0, 0.3, 0.03, 0.4],
        AgeGroup::Teen => [0.0, 0.2, 0.02, 0.2],
        AgeGroup::Young => [0.0, 0.0, 0.0, 0.0],
        AgeGroup::Middle => [0.0, -0.1, -0.01, -0.2],
        AgeGroup::Old => [0.0, -0.2, -0.08, -0.3],
    }
}

impl Wish {
    /// What follows from everything that is known about somebody.
    pub fn of(somebody: &Character) -> Self {
        if names::is_mask(&somebody.name) {
            return Self::masked();
        }
        let (gender, age) = (&somebody.gender, &somebody.age);
        let register = match gender.value {
            Gender::Female => Register::Woman,
            Gender::Male => Register::Man,
            Gender::Unknown if gender.basis == Basis::Default => Register::Any,
            Gender::Unknown => Register::Between,
        };
        let mut reasons = Vec::new();
        if register != Register::Any {
            let whose = match register {
                Register::Woman => "A woman's voice",
                Register::Man => "A man's voice",
                Register::Between | Register::Any => "A voice between a woman's and a man's",
            };
            reasons.push(because(whose, &gender.why));
        }
        if age.basis != Basis::Default {
            reasons.push(because(sounds(age.value), &age.why));
        }
        let mut pulls = Pulls::default();
        let mut pitch_by_word = false;
        for manner in &somebody.manner {
            for (word, clue) in clues_in(&manner.value) {
                pulls.add([clue.pitch, clue.liveliness, clue.pace, clue.brightness]);
                pitch_by_word |= clue.pitch != 0.0;
                reasons.push(because(&format!("{} for ‘{word}’", direction(clue)), &manner.why));
            }
        }
        let accent = somebody.manner.iter().find_map(|manner| Some((accent_in(&manner.value)?, &manner.why)));
        if let Some(((word, _), why)) = accent {
            reasons.push(because(&format!("The accent for ‘{word}’"), why));
        }
        if pulls.is_empty() && register != Register::Any {
            // Three nameless students should not be triplets.
            pulls.add([1.5 * leaning(&somebody.id.0), 0.0, 0.0, 0.0]);
        }
        pulls.add(of_age(age.value));
        let [pitch, liveliness, pace, brightness] = pulls.sum();
        Self {
            register,
            age: age.value,
            pitch: pitch.clamp(-4.0, 4.0),
            pitch_by_word,
            liveliness: liveliness.clamp(-1.0, 1.0),
            pace: (1.0 + pace).clamp(0.85, 1.15),
            brightness: brightness.clamp(-1.0, 1.0),
            accent: accent.map(|((_, tag), _)| tag),
            reasons,
        }
    }

    /// Whoever tells the story is heard for hours: calm, clear and out of everybody's way.
    pub fn narrator() -> Self {
        Self {
            register: Register::Any,
            age: AgeGroup::Middle,
            pitch: 0.0,
            pitch_by_word: false,
            liveliness: -0.5,
            pace: 1.0,
            brightness: 0.1,
            accent: None,
            reasons: vec!["A calm and clear voice, because it is heard for hours.".to_owned()],
        }
    }

    /// "???" must not give away whether a woman or a man hides behind it, nor how old they are.
    fn masked() -> Self {
        Self {
            register: Register::Between,
            age: AgeGroup::Young,
            pitch: 0.0,
            pitch_by_word: false,
            liveliness: -0.5,
            pace: 0.97,
            brightness: 0.0,
            accent: None,
            reasons: vec!["A voice that does not give away who hides behind this name.".to_owned()],
        }
    }
}

/// What pulls at the pitch, the liveliness, the pace and the brightness of a voice.
#[derive(Default)]
struct Pulls([Vec<f32>; 4]);

impl Pulls {
    fn add(&mut self, amounts: [f32; 4]) {
        for (pull, amount) in self.0.iter_mut().zip(amounts) {
            if amount != 0.0 {
                pull.push(amount);
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }

    /// The strongest in full, the next by half, the third by a third: "low", "gruff" and "grumpy" describe
    /// one voice, not three steps downstairs.
    fn sum(mut self) -> [f32; 4] {
        self.0.each_mut().map(|pull| {
            pull.sort_by(|a, b| b.abs().total_cmp(&a.abs()));
            pull.iter().zip(1_u8..).map(|(amount, place)| amount / f32::from(place)).sum()
        })
    }
}

fn direction(clue: &Clue) -> String {
    let mut words = Vec::new();
    for (amount, less, more) in [
        (clue.pitch, "lower", "higher"),
        (clue.liveliness, "calmer", "livelier"),
        (clue.pace, "slower", "faster"),
        (clue.brightness, "darker", "brighter"),
    ] {
        if amount != 0.0 {
            words.push(if amount < 0.0 { less } else { more });
        }
    }
    let direction = crate::text::list(&words);
    let mut letters = direction.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

const fn sounds(age: AgeGroup) -> &'static str {
    match age {
        AgeGroup::Child => "Like a child",
        AgeGroup::Teen => "Like a teenager",
        AgeGroup::Young => "Like a young adult",
        AgeGroup::Middle => "Like somebody between 35 and 60",
        AgeGroup::Old => "Like somebody old",
    }
}

fn because(what: &str, why: &str) -> String {
    if why.is_empty() { format!("{what}.") } else { format!("{what}: {why}") }
}

/// A number from -1 to 1 that is always and everywhere the same for the same id (FNV-1a).
fn leaning(id: &str) -> f32 {
    let mix = |hash: u32, byte: u8| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    let hash = id.bytes().fold(0x811c_9dc5, mix);
    (hash >> 16) as f32 / 32767.5 - 1.0
}
