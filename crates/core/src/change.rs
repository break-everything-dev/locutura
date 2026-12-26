//! What the player changes in a profile. The window and the command line both do it like this.

use crate::{AgeGroup, Basis, Character, Fact, Gender, Profile, Pronunciation, VoiceChoice, Voices};

/// Who is meant if nobody of the cast is.
pub const NARRATOR: &str = "";

/// What the player can change about somebody.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Whom the voice should sound like.
    Gender(Gender),
    /// How old.
    Age(AgeGroup),
    /// The other names, with commas between them.
    Aliases(String),
    /// One more word on how they speak.
    AddManner(String),
    /// One less.
    RemoveManner(usize),
    /// The pitch.
    Shift(f32),
    /// The pace.
    Pace(f32),
    /// Whether the voice may not be changed by anybody else.
    Keep(bool),
    /// This voice and no other.
    Voice {
        /// The engine.
        engine: String,
        /// Its voice.
        voice: String,
    },
    /// Who tells the story, by their id, or [`NARRATOR`] for nobody of the cast.
    ToldBy(String),
    /// They are not in the game.
    Remove,
}

const MINE: &str = "You have said so.";

/// Makes a change that the player wants, and says whether there was anything to change. What is said about a
/// voice is about the one on `engine`.
pub fn change(profile: &mut Profile, who: &str, engine: &str, change: &Change) -> bool {
    match change {
        Change::ToldBy(id) => {
            let teller = profile.cast.iter().find(|somebody| somebody.id.0 == *id);
            profile.told_by = teller.map(|somebody| somebody.id.clone());
            return true;
        }
        Change::Remove => {
            let before = profile.cast.len();
            profile.cast.retain(|somebody| somebody.id.0 != who);
            if profile.told_by.as_ref().is_some_and(|id| id.0 == who) {
                profile.told_by = None;
            }
            return profile.cast.len() != before;
        }
        _ => {}
    }
    let teller = if who == NARRATOR { profile.told_by.as_ref().map(|id| id.0.clone()) } else { None };
    let who = teller.as_deref().unwrap_or(who);
    let Some(somebody) = profile.cast.iter_mut().find(|somebody| somebody.id.0 == who) else {
        return who == NARRATOR && change_voice(&mut profile.narrator, engine, change);
    };
    change_voice(&mut somebody.voices, engine, change) || change_facts(somebody, change)
}

fn change_voice(voices: &mut Voices, engine: &str, change: &Change) -> bool {
    if let Change::Voice { engine, voice } = change {
        voices.give(VoiceChoice {
            engine: engine.clone(),
            voice: voice.clone(),
            shift: 0.0,
            pace: 1.0,
            chosen_by_player: true,
        });
        return true;
    }
    let Some(mut voice) = voices.on(engine).cloned() else { return false };
    match change {
        Change::Shift(shift) => (voice.shift, voice.chosen_by_player) = (*shift, true),
        Change::Pace(pace) => (voice.pace, voice.chosen_by_player) = (*pace, true),
        Change::Keep(keep) => voice.chosen_by_player = *keep,
        _ => return false,
    }
    voices.give(voice);
    true
}

fn change_facts(somebody: &mut Character, change: &Change) -> bool {
    match change {
        Change::Gender(gender) => {
            somebody.gender = mine(*gender);
            forget_voices(somebody);
        }
        Change::Age(age) => {
            somebody.age = mine(*age);
            forget_voices(somebody);
        }
        Change::Aliases(names) => {
            somebody.aliases =
                names.split(',').map(str::trim).filter(|name| !name.is_empty()).map(Into::into).collect();
        }
        Change::AddManner(words) => {
            let words = words.trim();
            if words.is_empty() || somebody.manner.iter().any(|fact| fact.value == words) {
                return false;
            }
            somebody.manner.push(mine(words.to_owned()));
        }
        Change::RemoveManner(place) if *place < somebody.manner.len() => drop(somebody.manner.remove(*place)),
        _ => return false,
    }
    true
}

fn mine<T>(value: T) -> Fact<T> {
    Fact { value, basis: Basis::Player, why: MINE.to_owned() }
}

/// The reader casts whoever has no voice. Those that the player has chosen stay.
fn forget_voices(somebody: &mut Character) {
    let chosen = somebody.voices.iter().filter(|voice| voice.chosen_by_player).cloned();
    somebody.voices = chosen.collect::<Vec<_>>().into();
}

/// Says how a word is pronounced, or, with nothing, that it is to be read as it stands. Returns whether
/// that is new.
pub fn pronounce(profile: &mut Profile, word: &str, sounds: &str) -> bool {
    let (word, sounds) = (word.trim(), sounds.trim());
    let before = profile.words.clone();
    profile.words.retain(|known| known.word != word);
    if !word.is_empty() && !sounds.is_empty() {
        let (word, sounds) = (word.to_owned(), sounds.to_owned());
        profile.words.push(Pronunciation { word, sounds });
        profile.words.sort_by_key(|known| known.word.to_lowercase());
    }
    profile.words != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(engine: &str, voice: &str) -> VoiceChoice {
        VoiceChoice {
            engine: engine.into(),
            voice: voice.into(),
            shift: 0.0,
            pace: 1.0,
            chosen_by_player: false,
        }
    }

    fn profile() -> Profile {
        let mut mirelle = Character::named("Mirelle");
        mirelle.voices = vec![voice("e", "emma"), voice("other", "bella")].into();
        Profile {
            narrator: vec![voice("e", "george")].into(),
            cast: vec![Character::named("Tobias"), mirelle],
            ..Profile::default()
        }
    }

    #[test]
    fn what_the_player_says_is_marked_and_brings_another_voice() {
        let mut profile = profile();
        assert!(change(&mut profile, "mirelle", "e", &Change::Age(AgeGroup::Old)));
        let mirelle = &profile.cast[1];
        assert_eq!((mirelle.age.value, mirelle.age.basis), (AgeGroup::Old, Basis::Player));
        assert!(mirelle.voices.is_empty(), "they no longer suit on any engine");
    }

    #[test]
    fn a_voice_that_the_player_has_chosen_stays_whatever_becomes_known() {
        let mut profile = profile();
        let chosen = Change::Voice { engine: "e".into(), voice: "ada".into() };
        assert!(change(&mut profile, "mirelle", "e", &chosen));
        assert!(change(&mut profile, "mirelle", "e", &Change::Gender(Gender::Male)));
        assert_eq!(profile.cast[1].voices.on("e").unwrap().voice, "ada");
    }

    #[test]
    fn if_somebody_tells_the_story_their_voice_is_the_narrators() {
        let mut profile = profile();
        assert!(change(&mut profile, NARRATOR, "e", &Change::ToldBy("mirelle".into())));
        assert!(change(&mut profile, NARRATOR, "e", &Change::Shift(-1.0)));
        assert!((profile.cast[1].voices.on("e").unwrap().shift + 1.0).abs() < f32::EPSILON);
        assert!(change(&mut profile, "mirelle", "e", &Change::Remove));
        assert_eq!(profile.told_by, None);
    }

    #[test]
    fn a_word_is_pronounced_in_one_way_only() {
        let mut profile = profile();
        pronounce(&mut profile, "Siobhan", "shih-VAWN");
        pronounce(&mut profile, " Siobhan ", "shiv-AWN");
        assert_eq!(profile.words.len(), 1);
        assert_eq!(profile.words[0].sounds, "shiv-AWN");
        pronounce(&mut profile, "Siobhan", "");
        assert_eq!(profile.words, []);
    }
}
