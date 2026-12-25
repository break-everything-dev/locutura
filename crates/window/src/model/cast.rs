//! The page *Cast*: who is in the game, how they sound, and how we know.

use locutura_core::{AgeGroup, Basis, Character, Fact, Gender, Profile, VoiceChoice, Voices};
use serde::Serialize;

use super::known::{Known, member};
use super::now::{NOBODY, colour};
use super::voices::{Voice, voice};
use super::words::{Choice, capital, count, list};

/// The narrator's place in the list. Characters never have an empty id.
pub const NARRATOR: &str = "";

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// The games that are remembered. The one that is being read says so.
    pub games: Vec<Choice>,
    /// The one that is open. Empty if there is none.
    pub game: String,
    /// Its title.
    pub title: String,
    /// "7 voices".
    pub summary: String,
    /// Who speaks in it.
    pub people: Vec<Row>,
    /// Whose sheet is open.
    pub person: Option<Person>,
    /// How words are said.
    pub words: Vec<Word>,
}

/// Somebody in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// Their id.
    pub key: String,
    /// Their name.
    pub name: String,
    /// Their colour.
    pub colour: i32,
    /// "Emma, a young woman".
    pub words: String,
    /// Whether there is a voice to be heard.
    pub has_voice: bool,
    /// Whether the player has chosen it.
    pub kept: bool,
    /// Whether their sheet is open.
    pub open: bool,
}

/// Somebody's sheet.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Person {
    /// Their id.
    pub key: String,
    /// Their name.
    pub name: String,
    /// Their colour.
    pub colour: i32,
    /// "Also shown as Mum and ???". Empty if there is only one name.
    pub also: String,
    /// The other names, as they are written into the field.
    pub aliases: String,
    /// Whether this is the narrator, about whom there is less to say.
    pub narrator: bool,
    /// Who tells the story, for the narrator's sheet; `NARRATOR` if it is nobody of the cast.
    pub told_by: String,
    /// Who could.
    pub tellers: Vec<Choice>,
    /// Their voice.
    pub voice: Voice,
    /// The id of the voice.
    pub voice_key: String,
    /// The engine of the voice, or the one that would speak.
    pub engine: String,
    /// Whom the voice should sound like.
    pub gender: Finding,
    /// How old.
    pub age: Finding,
    /// How they speak.
    pub manner: Vec<Trait>,
}

/// Something that is known, and how.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The value's name.
    pub key: &'static str,
    /// The origin's name.
    pub basis: &'static str,
    /// The origin in words.
    pub origin: &'static str,
    /// Where it was found.
    pub why: String,
}

/// A word on the way somebody speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trait {
    /// Its place in the list.
    pub key: String,
    /// The word.
    pub words: String,
    /// The origin's name.
    pub basis: &'static str,
    /// The origin in words.
    pub origin: &'static str,
    /// Where it was found.
    pub why: String,
}

/// How a word is said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Word {
    /// The word as the game writes it.
    pub key: String,
    /// How it sounds.
    pub sounds: String,
}

/// What the page shows about a game, with somebody's sheet open.
pub fn view(known: &Known, game: &str, open: &str) -> View {
    let games = known.games.iter().map(|entry| Choice {
        key: entry.id.clone(),
        words: if known.status.profile.as_ref() == Some(&entry.id) {
            format!("{}, being read", entry.title)
        } else {
            entry.title.clone()
        },
    });
    let mut view = View { games: games.collect(), game: game.to_owned(), ..View::default() };
    let Some(profile) = known.profiles.get(game) else { return view };
    view.title.clone_from(&profile.title);
    view.summary = summary(profile);
    view.people = people(known, profile, open);
    view.person = sheet(known, profile, open);
    view.words = profile
        .words
        .iter()
        .map(|word| Word { key: word.word.clone(), sounds: word.sounds.clone() })
        .collect();
    view
}

/// The game whose cast is shown: the one somebody has chosen, or the one that is being read, or any.
pub fn game(known: &Known, chosen: &str) -> String {
    let there_is = |id: &&str| known.games.iter().any(|game| game.id == **id);
    let first = known.games.first().map(|game| game.id.as_str());
    let shown = Some(chosen).filter(there_is).or(known.status.profile.as_deref()).or(first);
    shown.unwrap_or_default().to_owned()
}

/// "7 voices", as it stands under the page's name in the rail.
pub fn summary(profile: &Profile) -> String {
    capital(&count(profile.cast.len() + 1, "voice"))
}

fn people(known: &Known, profile: &Profile, open: &str) -> Vec<Row> {
    let row = |key: &str, name: &str, colour, choice: Option<&VoiceChoice>| {
        let voice = voice(known, choice);
        Row {
            key: key.to_owned(),
            name: name.to_owned(),
            colour,
            words: voice.summary,
            has_voice: voice.here,
            kept: voice.kept,
            open: open == key,
        }
    };
    let mut cast: Vec<_> = profile.cast.iter().enumerate().collect();
    cast.sort_by_key(|(_, character)| std::cmp::Reverse(character.weight));
    let narrator = row(NARRATOR, "Narrator", NOBODY, known.voice_of(narration(profile)));
    let character = |(place, somebody): (usize, &Character)| {
        row(&somebody.id.0, &somebody.name, colour(place), known.voice_of(&somebody.voices))
    };
    std::iter::once(narrator).chain(cast.into_iter().map(character)).collect()
}

/// The voices of somebody, or of the narrator.
pub fn voices_of<'cast>(profile: &'cast Profile, who: &str) -> Option<&'cast Voices> {
    if who == NARRATOR { Some(narration(profile)) } else { Some(&member(profile, who)?.1.voices) }
}

/// The voices that tell the story, which may be lent by one of the characters.
fn narration(profile: &Profile) -> &Voices {
    let teller = profile.told_by.as_ref().and_then(|id| member(profile, &id.0));
    teller.map_or(&profile.narrator, |(_, somebody)| &somebody.voices)
}

fn sheet(known: &Known, profile: &Profile, open: &str) -> Option<Person> {
    let engine = known.engine().map(|engine| engine.id.clone()).unwrap_or_default();
    if open == NARRATOR {
        let choice = known.voice_of(narration(profile));
        let nobody = Choice::new(NARRATOR, "Nobody of the cast");
        let cast = profile.cast.iter();
        let tellers = cast.map(|one| Choice::new(&one.id.0, &one.name));
        return Some(Person {
            key: NARRATOR.into(),
            name: "Narrator".into(),
            colour: NOBODY,
            also: String::new(),
            aliases: String::new(),
            narrator: true,
            told_by: profile.told_by.as_ref().map(|id| id.0.clone()).unwrap_or_default(),
            tellers: std::iter::once(nobody).chain(tellers).collect(),
            voice: voice(known, choice),
            voice_key: choice.map(|choice| choice.voice.clone()).unwrap_or_default(),
            engine: choice.map_or(engine, |choice| choice.engine.clone()),
            gender: Finding::default(),
            age: Finding::default(),
            manner: Vec::new(),
        });
    }
    let (place, somebody) = member(profile, open)?;
    let choice = known.voice_of(&somebody.voices);
    let manner = somebody.manner.iter().enumerate().map(|(place, fact)| Trait {
        key: place.to_string(),
        words: fact.value.clone(),
        basis: basis(fact.basis),
        origin: origin(fact.basis),
        why: fact.why.clone(),
    });
    Some(Person {
        key: open.to_owned(),
        name: somebody.name.clone(),
        colour: colour(place),
        also: if somebody.aliases.is_empty() {
            String::new()
        } else {
            format!("The game also writes {}.", list(&somebody.aliases))
        },
        aliases: somebody.aliases.join(", "),
        narrator: false,
        told_by: String::new(),
        tellers: Vec::new(),
        voice: voice(known, choice),
        voice_key: choice.map(|choice| choice.voice.clone()).unwrap_or_default(),
        engine: choice.map_or(engine, |choice| choice.engine.clone()),
        gender: fact(&somebody.gender, gender_key(somebody.gender.value)),
        age: fact(&somebody.age, age_key(somebody.age.value)),
        manner: manner.collect(),
    })
}

fn fact<T>(fact: &Fact<T>, key: &'static str) -> Finding {
    Finding { key, basis: basis(fact.basis), origin: origin(fact.basis), why: fact.why.clone() }
}

/// The name of an origin, by which the page finds its sign.
pub const fn basis(basis: Basis) -> &'static str {
    match basis {
        Basis::Player => "player",
        Basis::Documented => "documented",
        Basis::Inferred => "inferred",
        Basis::Default => "unknown",
    }
}

/// How we know something, in words.
pub const fn origin(basis: Basis) -> &'static str {
    match basis {
        Basis::Player => "Your choice",
        Basis::Documented => "Documented",
        Basis::Inferred => "Inferred",
        Basis::Default => "Not known",
    }
}

const GENDERS: [(Gender, &str); 3] =
    [(Gender::Female, "female"), (Gender::Male, "male"), (Gender::Unknown, "unknown")];
const AGES: [(AgeGroup, &str); 5] = [
    (AgeGroup::Child, "child"),
    (AgeGroup::Teen, "teen"),
    (AgeGroup::Young, "young"),
    (AgeGroup::Middle, "middle"),
    (AgeGroup::Old, "old"),
];

fn gender_key(gender: Gender) -> &'static str {
    GENDERS.iter().find(|(one, _)| *one == gender).map_or("", |(_, key)| key)
}

fn age_key(age: AgeGroup) -> &'static str {
    AGES.iter().find(|(one, _)| *one == age).map_or("", |(_, key)| key)
}

/// Whom a voice can sound like and how old, for the two choices on a sheet.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Choices {
    /// Whom.
    pub genders: Vec<Choice>,
    /// How old.
    pub ages: Vec<Choice>,
}

/// The two choices on a sheet.
pub fn choices() -> Choices {
    let option = Choice::new;
    Choices {
        genders: vec![option("female", "A woman"), option("male", "A man"), option("unknown", "Either")],
        ages: vec![
            option("child", "A child"),
            option("teen", "A teenager"),
            option("young", "Young"),
            option("middle", "Middle-aged"),
            option("old", "Old"),
        ],
    }
}

/// What the player can change about somebody.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Whom the voice should sound like, by its name on the page.
    Gender(String),
    /// How old, likewise.
    Age(String),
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
    /// Who tells the story. Only for the narrator.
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
            profile.told_by = member(profile, id).map(|(_, somebody)| somebody.id.clone());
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
        Change::Gender(key) => {
            let Some((gender, _)) = GENDERS.iter().find(|(_, one)| one == key) else { return false };
            somebody.gender = mine(*gender);
            forget_voices(somebody);
        }
        Change::Age(key) => {
            let Some((age, _)) = AGES.iter().find(|(_, one)| one == key) else { return false };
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
        profile.words.push(locutura_core::Pronunciation { word, sounds });
        profile.words.sort_by_key(|known| known.word.to_lowercase());
    }
    profile.words != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        serde_json::from_str(
            r#"{
                "id": "lantern", "title": "The Lantern House",
                "narrator": [{"engine": "e", "voice": "george"}],
                "cast": [
                    {"id": "tobias", "name": "Tobias", "weight": 1},
                    {"id": "mirelle", "name": "Mirelle", "weight": 9, "aliases": ["Mira", "Mum"],
                     "gender": {"value": "female", "basis": "documented", "why": "vndb.org"},
                     "voices": [{"engine": "e", "voice": "emma"}, {"engine": "other", "voice": "bella"}]}
                ]
            }"#,
        )
        .unwrap()
    }

    fn known() -> Known {
        let mut known = Known::default();
        known.profiles.insert("lantern".into(), profile());
        known
    }

    #[test]
    fn whoever_matters_most_comes_first_and_keeps_their_colour() {
        let people = view(&known(), "lantern", NARRATOR).people;
        let seen: Vec<_> = people.iter().map(|row| (row.name.as_str(), row.colour)).collect();
        assert_eq!(seen, [("Narrator", NOBODY), ("Mirelle", 1), ("Tobias", 0)]);
        assert_eq!(people[2].words, "No voice yet");
    }

    #[test]
    fn a_sheet_says_how_we_know() {
        let person = view(&known(), "lantern", "mirelle").person.unwrap();
        assert_eq!((person.gender.key, person.gender.origin), ("female", "Documented"));
        assert_eq!(person.gender.why, "vndb.org");
        assert_eq!(person.age.origin, "Not known");
        assert_eq!(person.also, "The game also writes Mira and Mum.");
    }

    #[test]
    fn what_the_player_says_is_marked_and_brings_another_voice() {
        let mut profile = profile();
        assert!(change(&mut profile, "mirelle", "e", &Change::Age("old".into())));
        let mirelle = &profile.cast[1];
        assert_eq!((mirelle.age.value, mirelle.age.basis), (AgeGroup::Old, Basis::Player));
        assert!(mirelle.voices.is_empty(), "they no longer suit on any engine");
    }

    #[test]
    fn a_voice_that_the_player_has_chosen_stays_whatever_becomes_known() {
        let mut profile = profile();
        let chosen = Change::Voice { engine: "e".into(), voice: "ada".into() };
        assert!(change(&mut profile, "mirelle", "e", &chosen));
        assert!(change(&mut profile, "mirelle", "e", &Change::Gender("male".into())));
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
        assert!(profile.words.is_empty());
    }

    #[test]
    fn the_cast_of_the_running_game_is_shown_until_another_is_chosen() {
        let mut known = known();
        assert_eq!(game(&known, ""), "");
        for id in ["harbour", "lantern"] {
            known.games.push(locutura_protocol::ProfileEntry { id: id.into(), title: id.into(), cast: 1 });
        }
        assert_eq!(game(&known, ""), "harbour");
        known.status.profile = Some("lantern".into());
        assert_eq!(game(&known, ""), "lantern");
        assert_eq!(game(&known, "harbour"), "harbour");
    }
}
