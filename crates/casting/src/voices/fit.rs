//! How well a voice fits a wish, and how close it is to those that are already heard.
//!
//! All numbers are penalties in the same currency: 1 is a difference that one notices when both voices are
//! played one after the other, 10 is somebody else.

use locutura_core::{AgeGroup, Gender, VoiceCard, VoiceChoice};

use super::{
    weight,
    wish::{Register, Wish},
};

/// Worse than anything else together: a man's voice for a woman ends the illusion.
const WRONG_GENDER: f32 = 30.0;
/// The card does not say whose voice it is.
const GENDER_NOT_SAID: f32 = 3.0;
const PER_AGE_STEP: f32 = 1.5;
const PER_SEMITONE: f32 = 0.4;
/// If a word asks for the pitch: whoever reads "a deep voice" waits for one.
const PER_SEMITONE_BY_WORD: f32 = 0.65;
const PER_LIVELINESS: f32 = 2.0;
const PER_BRIGHTNESS: f32 = 1.2;
const PER_PACE: f32 = 4.0;
/// More than a gap in age: a voice can be moved a little, but not brought up again.
const WRONG_REGION: f32 = 4.5;
/// For somebody of middling importance and a voice that is hardly understood.
const POOR_QUALITY: f32 = 7.0;

/// For sounding like somebody who is heard already.
const SIMILAR: f32 = 3.0;
/// For having the very voice of somebody else: at least so much,
const SHARED: f32 = 5.0;
/// and so much more if one of the two matters most. More than any voice can miss a wish by, but for the
/// wrong gender.
const SHARED_BY_THE_IMPORTANT: f32 = 15.0;

/// For a voice that people take for the one of somebody else: nearly as bad as the very same one.
const ALIKE: f32 = 0.8;

/// What is usual if an engine has no voices of a kind to measure, in hertz.
const USUAL_WOMAN: f32 = 200.0;
const USUAL_MAN: f32 = 115.0;

/// A voice, and how it compares with the other voices of its engine.
#[derive(Debug, Clone, Copy)]
pub struct Voice<'a> {
    pub card: &'a VoiceCard,
    /// Its place among the voices of the same gender, from -1 to 1. Engines measure in their own ways, but
    /// the liveliest is the liveliest.
    liveliness: f32,
    brightness: f32,
}

/// Everybody whom an engine can offer.
pub struct Ensemble<'a> {
    pub voices: Vec<Voice<'a>>,
    woman_hz: f32,
    man_hz: f32,
}

/// Somebody who is heard already.
pub struct Heard<'a> {
    pub voice: Voice<'a>,
    pub shift: f32,
    pub weight: u32,
}

impl<'a> Ensemble<'a> {
    /// The voices in an order of their own, so that nothing depends on the order of the cards.
    pub fn of(cards: &'a [VoiceCard]) -> Self {
        let mut sorted: Vec<&VoiceCard> = cards.iter().filter(|card| card.pitch_hz > 0.0).collect();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        sorted.dedup_by(|a, b| a.id == b.id);
        let voices = sorted
            .iter()
            .map(|card| {
                let kin = || sorted.iter().filter(|other| other.gender == card.gender);
                Voice {
                    card,
                    liveliness: place(card.liveliness, kin().map(|other| other.liveliness)),
                    brightness: place(card.brightness, kin().map(|other| other.brightness)),
                }
            })
            .collect();
        let middle = |gender, usual| {
            let adult = |card: &&&VoiceCard| card.gender == gender && card.age != AgeGroup::Child;
            let mut pitches: Vec<f32> = sorted.iter().filter(adult).map(|card| card.pitch_hz).collect();
            pitches.sort_by(f32::total_cmp);
            pitches.get(pitches.len() / 2).copied().unwrap_or(usual)
        };
        Self {
            voices,
            woman_hz: middle(Gender::Female, USUAL_WOMAN),
            man_hz: middle(Gender::Male, USUAL_MAN),
        }
    }

    /// The voices of women or of men alone, which compare with the others as before.
    pub fn only(&self, gender: Gender) -> Self {
        let voices = self.voices.iter().filter(|voice| voice.card.gender == gender).copied().collect();
        Self { voices, woman_hz: self.woman_hz, man_hz: self.man_hz }
    }

    /// The pitch that a wish asks for. Nothing if any will do.
    pub fn pitch_hz(&self, wish: &Wish) -> Option<f32> {
        let (usual, of_age) = match (wish.register, wish.age) {
            // Before their voices break, boys sound like girls.
            (Register::Woman | Register::Man | Register::Any, AgeGroup::Child) => (self.woman_hz, 4.0),
            (Register::Any, _) => return None,
            (Register::Between, _) => ((self.woman_hz * self.man_hz).sqrt(), 0.0),
            (Register::Woman, AgeGroup::Teen) => (self.woman_hz, 1.5),
            (Register::Woman, AgeGroup::Young) => (self.woman_hz, 0.5),
            (Register::Woman, AgeGroup::Middle) => (self.woman_hz, -0.5),
            (Register::Woman, AgeGroup::Old) => (self.woman_hz, -1.0),
            (Register::Man, AgeGroup::Teen) => (self.man_hz, 2.5),
            (Register::Man, AgeGroup::Young) => (self.man_hz, 0.5),
            (Register::Man, AgeGroup::Middle) => (self.man_hz, -0.5),
            (Register::Man, AgeGroup::Old) => (self.man_hz, 0.0),
        };
        Some(higher(usual, of_age + wish.pitch))
    }

    /// How far a voice is from the wish. 0 is perfect.
    pub fn misfit(&self, wish: &Wish, voice: &Voice, how_much: u32) -> f32 {
        let card = voice.card;
        let per_semitone = match wish.age {
            _ if wish.pitch_by_word => PER_SEMITONE_BY_WORD,
            // Most of a child's pitch has to be made, and every semitone of that is heard.
            AgeGroup::Child => 1.5 * PER_SEMITONE,
            _ => PER_SEMITONE,
        };
        let pitch = self.pitch_hz(wish).map_or(0.0, |wanted| semitones(wanted, card.pitch_hz).abs());
        let lacking = 1.0 - card.quality;
        let region = wish.accent.map_or(0.0, |accent| region_gap(accent, &card.accent.0));
        gender_gap(wish, card)
            + PER_AGE_STEP * (years(wish.age) - years(card.age)).abs()
            + per_semitone * pitch.min(12.0)
            + PER_LIVELINESS * (wish.liveliness - voice.liveliness).abs()
            + PER_BRIGHTNESS * (wish.brightness - voice.brightness).abs()
            + PER_PACE * (wish.pace - card.pace).abs().min(0.3)
            + region
            + POOR_QUALITY * (0.6 + 0.014 * how_much.min(weight::NARRATOR) as f32) * lacking * lacking
    }
}

/// How much a voice would be mistaken for those that are heard already.
///
/// Who talks to whom is not known, only how much everybody matters. So those who matter are taken to meet
/// everybody, and those who hardly appear are taken to hardly ever meet each other: they share first.
pub fn crowding(voice: &Voice, how_much: u32, heard: &[Heard]) -> f32 {
    let importance = |other: &Heard| how_much.max(other.weight).min(weight::PROTAGONIST) as f32 / 100.0;
    let sharers = || heard.iter().filter(|other| other.voice.card.id == voice.card.id);
    let sharing =
        sharers().map(|other| SHARED + SHARED_BY_THE_IMPORTANT * importance(other)).fold(0.0, f32::max);
    let is_alike = |other: &&Heard| {
        voice.card.alike.contains(&other.voice.card.id) || other.voice.card.alike.contains(&voice.card.id)
    };
    let alike = heard.iter().filter(is_alike);
    let alike = alike.map(|other| ALIKE * (SHARED + SHARED_BY_THE_IMPORTANT * importance(other)));
    let sharing = alike.fold(sharing, f32::max);
    // A third and fourth one come only when all the others have a second.
    let queue = 2.0 * (sharers().count().max(1) - 1) as f32;
    let mut near: Vec<f32> = heard
        .iter()
        .filter(|other| other.voice.card.id != voice.card.id)
        .map(|other| SIMILAR * (0.4 + 0.6 * importance(other)) * nearness(voice, other))
        .collect();
    near.sort_by(|a, b| b.total_cmp(a));
    // The nearest counts in full. The others add a little, so that a large cast uses all voices there are.
    let similar = near.first().map_or(0.0, |nearest| nearest + 0.1 * near[1..].iter().sum::<f32>());
    sharing + queue + similar
}

/// From 0 to 1: how likely somebody mistakes one for the other.
fn nearness(voice: &Voice, other: &Heard) -> f32 {
    let (one, two) = (voice.card, other.voice.card);
    let squares = [
        semitones(one.pitch_hz, higher(two.pitch_hz, other.shift)) / 2.0,
        (voice.liveliness - other.voice.liveliness) / 0.8,
        (voice.brightness - other.voice.brightness) / 0.6,
        (one.pace - two.pace) / 0.15,
        (years(one.age) - years(two.age)) / 1.5,
        if one.accent == two.accent { 0.0 } else { 1.0 },
        if one.gender == two.gender { 0.0 } else { 2.0 },
    ];
    1.0 / (1.0 + squares.iter().map(|gap| gap * gap).sum::<f32>())
}

fn gender_gap(wish: &Wish, card: &VoiceCard) -> f32 {
    let wanted = match wish.register {
        Register::Any | Register::Between => return 0.0,
        _ if wish.age == AgeGroup::Child && card.age != AgeGroup::Child => Gender::Female,
        Register::Woman => Gender::Female,
        Register::Man => Gender::Male,
    };
    match card.gender {
        Gender::Unknown => GENDER_NOT_SAID,
        offered if offered == wanted => 0.0,
        _ => WRONG_GENDER,
    }
}

/// `en-GB` is what `en-GB-SCT` belongs to, and next best.
fn region_gap(wanted: &str, offered: &str) -> f32 {
    let region = |tag: &str| tag.split('-').take(2).collect::<Vec<_>>().join("-").to_lowercase();
    if wanted.eq_ignore_ascii_case(offered) {
        0.0
    } else if region(wanted) == region(offered) {
        WRONG_REGION / 5.0
    } else {
        WRONG_REGION
    }
}

/// Where the groups lie on a line. Teenagers and young adults are closer than the rest.
const fn years(age: AgeGroup) -> f32 {
    match age {
        AgeGroup::Child => 0.0,
        AgeGroup::Teen => 1.0,
        AgeGroup::Young => 1.6,
        AgeGroup::Middle => 2.6,
        AgeGroup::Old => 3.6,
    }
}

/// The place of a value among others, from -1 for the lowest to 1 for the highest.
fn place(value: f32, others: impl Iterator<Item = f32>) -> f32 {
    let (mut below, mut above) = (0_u16, 0_u16);
    for other in others {
        if other < value {
            below += 1;
        } else if other > value {
            above += 1;
        }
    }
    let all = f32::from(below) + f32::from(above);
    if all == 0.0 { 0.0 } else { (f32::from(below) - f32::from(above)) / all }
}

/// The interval between two pitches. The logarithm is not the system's: it has to be the same everywhere, or
/// the same profile would be cast differently on another computer.
pub fn semitones(high: f32, low: f32) -> f32 {
    12.0 * libm::log2f(high / low)
}

fn higher(pitch_hz: f32, semitones: f32) -> f32 {
    pitch_hz * libm::exp2f(semitones / 12.0)
}

/// The voice with what it still needs to fit the wish. Small steps only: a voice that is moved far sounds
/// like a machine, and nobody hears less than half a semitone.
pub fn adjusted(
    ensemble: &Ensemble,
    wish: &Wish,
    voice: &Voice,
    heard: &[Heard],
    engine: &str,
) -> VoiceChoice {
    let (lowest, highest) = match wish.age {
        AgeGroup::Child => (0.0, 3.0),
        AgeGroup::Teen => (-0.5, 1.5),
        _ => (-1.5, 1.5),
    };
    let missing = ensemble.pitch_hz(wish).map_or(0.0, |wanted| semitones(wanted, voice.card.pitch_hz));
    let share = if wish.age == AgeGroup::Child { 1.0 } else { 0.5 };
    let step = |shift: f32| ((shift * 2.0).round() / 2.0).clamp(lowest, highest) + 0.0;
    let wanted = step(missing * share);
    // Whoever shares a voice is told apart by the pitch, as far as that goes.
    let used: Vec<f32> =
        heard.iter().filter(|other| other.voice.card.id == voice.card.id).map(|other| other.shift).collect();
    let distance = |shift: f32| used.iter().map(|other| (shift - other).abs()).fold(1.0, f32::min);
    let mut shift = wanted;
    for other in [wanted + 1.0, wanted - 1.0, wanted + 2.0, wanted - 2.0].map(step) {
        if distance(other) > distance(shift) {
            shift = other;
        }
    }
    VoiceChoice {
        engine: engine.to_owned(),
        voice: voice.card.id.clone(),
        shift,
        pace: ((wish.pace / voice.card.pace).clamp(0.85, 1.2) * 100.0).round() / 100.0,
        chosen_by_player: false,
    }
}
