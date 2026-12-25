//! Recognises names of the same person: "Vale Mira", "Mira Vale", "Mira-san" and "Miss Vale".

use std::collections::BTreeSet;

use locutura_core::{Basis, Character, Fact, Gender};

use super::{
    spelling, split,
    words::{TITLES, is_common},
};

/// The words of a name, without order, titles and differences of spelling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameWords {
    words: BTreeSet<String>,
    gender: Gender,
}

impl NameWords {
    /// Takes a name apart.
    pub fn of(name: &str) -> Self {
        let mut words: Vec<String> = split(name).map(|word| spelling(&word)).collect();
        let mut gender = Gender::Unknown;
        // "Sensei" alone is what somebody is called, not a title.
        while words.len() > 1 {
            let at_the_end = |word: &String| TITLES.iter().find(|(title, _)| title == word);
            let (place, title) = match (at_the_end(&words[0]), words.last().and_then(at_the_end)) {
                (Some(title), _) => (0, title),
                (None, Some(title)) => (words.len() - 1, title),
                (None, None) => break,
            };
            gender = if title.1 == Gender::Unknown { gender } else { title.1 };
            words.remove(place);
        }
        Self { words: words.into_iter().collect(), gender }
    }

    fn is_same(&self, other: &Self) -> bool {
        !self.words.is_empty() && self.words == other.words && !contradict(self.gender, other.gender)
    }

    /// "Mira" is a part of "Mira Vale".
    fn is_part_of(&self, other: &Self) -> bool {
        let says_who = |word: &String| word.chars().count() > 1 && !is_common(word);
        self.words.iter().any(says_who)
            && self.words.is_subset(&other.words)
            && !contradict(self.gender, other.gender)
    }
}

/// How sure it is that two entries are the same person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Likeness {
    /// They have nothing in common.
    None,
    /// One name is a part of the other. It is the same person if nobody else fits as well.
    Perhaps,
    /// They share a name.
    Certain,
}

/// Compares two people by all their names.
pub fn likeness(one: &Character, other: &Character) -> Likeness {
    let (ours, theirs) = (names(one), names(other));
    let any = |test: fn(&NameWords, &NameWords) -> bool| {
        ours.iter().any(|our| theirs.iter().any(|their| test(our, their)))
    };
    if any(NameWords::is_same) {
        Likeness::Certain
    } else if contradict(reliable(&one.gender), reliable(&other.gender)) {
        Likeness::None
    } else if any(|a, b| a.is_part_of(b) || b.is_part_of(a)) {
        Likeness::Perhaps
    } else {
        Likeness::None
    }
}

fn names(somebody: &Character) -> Vec<NameWords> {
    std::iter::once(&somebody.name).chain(&somebody.aliases).map(|name| NameWords::of(name)).collect()
}

/// A gender that somebody has only concluded may be wrong, and is no reason to tell two people apart.
fn reliable(gender: &Fact<Gender>) -> Gender {
    match gender.basis {
        Basis::Player | Basis::Documented => gender.value,
        Basis::Inferred | Basis::Default => Gender::Unknown,
    }
}

fn contradict(one: Gender, other: Gender) -> bool {
    matches!((one, other), (Gender::Female, Gender::Male) | (Gender::Male, Gender::Female))
}

#[cfg(test)]
mod tests {
    use locutura_core::CharacterId;

    use super::*;

    fn somebody(name: &str, aliases: &[&str], gender: Gender) -> Character {
        Character {
            id: CharacterId(name.to_owned()),
            name: name.to_owned(),
            aliases: aliases.iter().map(|&alias| alias.to_owned()).collect(),
            gender: Fact { value: gender, basis: Basis::Documented, why: String::new() },
            age: Fact::default(),
            manner: Vec::new(),
            weight: 0,
            voices: locutura_core::Voices::default(),
        }
    }

    fn compared(one: &str, other: &str) -> Likeness {
        likeness(&somebody(one, &[], Gender::Unknown), &somebody(other, &[], Gender::Unknown))
    }

    #[test]
    fn the_same_name_in_another_dress() {
        for (one, other) in [
            ("Vale Mira", "Mira Vale"),
            ("Mira", "Mira-san"),
            ("Dr. Orlo", "Orlo"),
            ("Satou Yūto", "Yuuto Satoh"),
            ("Zoë", "ZOE"),
            ("O'Dell", "ODell"),
            ("Sensei", "sensei"),
        ] {
            assert_eq!(compared(one, other), Likeness::Certain, "{one}, {other}");
        }
    }

    #[test]
    fn a_part_of_a_name_may_be_the_likeness() {
        assert_eq!(compared("Mira", "Mira Vale"), Likeness::Perhaps);
        assert_eq!(compared("Miss Vale", "Mira Vale"), Likeness::Perhaps);
    }

    #[test]
    fn different_people_stay_apart() {
        for (one, other) in [
            ("Mr. Vale", "Mrs. Vale"),
            ("Girl A", "Girl B"),
            ("Girl", "Girl A"),
            ("???", "???"),
            ("Mira Vale", "Tomas Vale"),
        ] {
            assert_eq!(compared(one, other), Likeness::None, "{one}, {other}");
        }
        let (woman, man) = (somebody("Vale", &[], Gender::Female), somebody("Tomas Vale", &[], Gender::Male));
        assert_eq!(likeness(&woman, &man), Likeness::None);
    }

    #[test]
    fn an_alias_is_as_good_as_a_name() {
        let one = somebody("Mira Vale", &["ミラ"], Gender::Unknown);
        assert_eq!(likeness(&one, &somebody("ミラ", &[], Gender::Unknown)), Likeness::Certain);
    }
}
