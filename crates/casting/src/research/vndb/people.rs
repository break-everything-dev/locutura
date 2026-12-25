use locutura_core::{AgeGroup, Basis, Character, CharacterId, Fact, Gender, Voices};

use super::{
    answers::Person,
    traits::{self, Says},
};
use crate::{
    names::split,
    store::{LONGEST_NAME, MOST_MANNERS},
    text::tidy,
    voices::weight,
};

/// Somebody as they first appear in that game, or nobody if their being there is a secret.
pub fn character(person: &Person, game: &str) -> Option<Character> {
    let weight = person
        .vns
        .iter()
        .filter(|part| part.id == game && part.spoiler == 0)
        .map(|part| match part.role.as_str() {
            "main" => weight::PROTAGONIST,
            "primary" => weight::MAIN,
            "side" => weight::SIDE,
            _ => weight::MINOR,
        })
        .max()?;
    let name = tidy(&person.name, LONGEST_NAME);
    if name.is_empty() {
        return None;
    }
    let says = traits::read(&person.traits);
    Some(Character {
        id: CharacterId(String::new()),
        aliases: aliases(person, &name),
        gender: gender(person),
        age: age(person, &says),
        manner: manner(&says),
        weight,
        voices: Voices::default(),
        name,
    })
}

/// What people take the character for. If the truth is another one, that is a spoiler, and it does not leave
/// this function.
fn gender(person: &Person) -> Fact<Gender> {
    let apparent = |pair: &Option<Vec<Option<String>>>| pair.as_ref()?.first()?.clone();
    let value = match apparent(&person.gender).or_else(|| apparent(&person.sex)).as_deref() {
        Some("f") => Gender::Female,
        Some("m") => Gender::Male,
        Some(_) => Gender::Unknown,
        None => return Fact::default(),
    };
    documented(value, "VNDB lists it.".to_owned())
}

fn age(person: &Person, says: &[(&'static str, Says)]) -> Fact<AgeGroup> {
    let looks = says.iter().find_map(|(name, says)| match says {
        Says::Looks(age) => Some(documented(*age, format!("VNDB lists ‘{name}’ for the looks."))),
        _ => None,
    });
    let years = || {
        let years = person.age?;
        Some(documented(age_group(years), format!("VNDB gives the age as {years}.")))
    };
    let suggested = || {
        says.iter().find_map(|(name, says)| match says {
            Says::Suggests(age) => {
                Some(Fact { value: *age, basis: Basis::Inferred, why: format!("VNDB lists ‘{name}’.") })
            }
            _ => None,
        })
    };
    looks.or_else(years).or_else(suggested).unwrap_or_default()
}

/// The group for a number of years.
pub const fn age_group(years: u32) -> AgeGroup {
    match years {
        0..=12 => AgeGroup::Child,
        13..=19 => AgeGroup::Teen,
        20..=34 => AgeGroup::Young,
        35..=59 => AgeGroup::Middle,
        _ => AgeGroup::Old,
    }
}

fn manner(says: &[(&'static str, Says)]) -> Vec<Fact<String>> {
    let mut manner: Vec<Fact<String>> = Vec::new();
    for (name, says) in says {
        let Says::Manner(word) = says else { continue };
        if manner.len() < MOST_MANNERS && manner.iter().all(|known| known.value != *word) {
            manner.push(documented((*word).to_owned(), format!("VNDB lists ‘{name}’.")));
        }
    }
    manner
}

/// The original spelling, and nicknames made from the name.
///
/// The other aliases stay where they are. Many of them are who somebody *really* is, and the database has no
/// mark for that. If the game shows such a name one day, it will be somebody new to the listener as well.
fn aliases(person: &Person, name: &str) -> Vec<String> {
    let original =
        person.original.as_deref().map(|original| tidy(original, LONGEST_NAME)).unwrap_or_default();
    let own: Vec<String> = split(name).chain(split(&original)).collect();
    let mut aliases = vec![original];
    for alias in &person.aliases {
        let alias = tidy(alias, LONGEST_NAME);
        let words: Vec<String> = split(&alias).collect();
        if words.iter().all(|word| own.iter().any(|own| is_nickname(word, own))) && !words.is_empty() {
            aliases.push(alias);
        }
    }
    let mut unique: Vec<String> = Vec::new();
    for alias in aliases {
        if !alias.is_empty() && alias != name && !unique.contains(&alias) {
            unique.push(alias);
        }
    }
    unique
}

/// Whether a word begins like a name: "Miri" for "Miranda", but not "Queen".
fn is_nickname(word: &str, name: &str) -> bool {
    // Two letters of other scripts are as much as three of ours.
    let enough = if word.is_ascii() { 3 } else { 2 };
    word == name || word.chars().zip(name.chars()).take_while(|(a, b)| a == b).count() >= enough
}

fn documented<T>(value: T, why: String) -> Fact<T> {
    Fact { value, basis: Basis::Documented, why }
}
