use locutura_core::{AgeGroup, Basis, Fact, Gender};

use super::{
    given::{Whose, look_up},
    split,
    words::{AGES, PEOPLE},
};

/// Endings that hardly ever belong to anybody else. The first that fits is taken.
///
/// Many others that come to mind are not here, because they are common in family names: -mi, -ka, -na, -shi.
const JAPANESE_ENDINGS: [(&str, Gender); 11] = [
    ("hiko", Gender::Male),
    ("ko", Gender::Female),
    ("suke", Gender::Male),
    ("rou", Gender::Male),
    ("taro", Gender::Male),
    ("jiro", Gender::Male),
    ("ichiro", Gender::Male),
    ("ichi", Gender::Male),
    ("hito", Gender::Male),
    ("hei", Gender::Male),
    ("nori", Gender::Male),
];
const EUROPEAN_ENDINGS: [(&str, Gender); 4] =
    [("ella", Gender::Female), ("elle", Gender::Female), ("ette", Gender::Female), ("issa", Gender::Female)];
/// Shorter names have no ending to speak of.
const SHORTEST: usize = 4;

/// What a name says about its owner, as far as that is safe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NameSays {
    /// A woman or a man, or nothing.
    pub gender: Fact<Gender>,
    /// How old, or nothing.
    pub age: Fact<AgeGroup>,
}

/// Whether the name plate hides who speaks: "???", or nothing but signs.
pub fn is_mask(name: &str) -> bool {
    let words: Vec<String> = split(name).collect();
    words.is_empty() || matches!(words.as_slice(), [only] if only == "unknown")
}

/// Listens to a name: "Old Man", "Mira's mother", "Hanako", "Mr. Vale".
pub fn listen_to(name: &str) -> NameSays {
    let words: Vec<String> = split(name).collect();
    // "Woman in the Red Coat" is about the woman.
    let end = words.iter().position(|word| ["of", "in", "with", "from"].contains(&word.as_str()));
    let words = &words[..end.filter(|&end| end > 0).unwrap_or(words.len())];

    // "Girl's Father" is a father: the last one counts.
    let person = words.iter().rev().find_map(|word| {
        let known = PEOPLE.iter().find(|(known, ..)| known.split(' ').any(|one| one == word))?;
        Some((word, known.1, known.2))
    });
    let mut says = NameSays::default();
    if let Some((word, gender, age)) = person {
        let why = format!("It follows from the word ‘{word}’.");
        if gender != Gender::Unknown {
            says.gender = documented(gender, why.clone());
        }
        says.age = age.map_or_else(Fact::default, |age| documented(age, why));
        for word in words {
            if let Some((_, age)) = AGES.iter().find(|(known, _)| known.split(' ').any(|one| one == word)) {
                says.age = documented(*age, format!("It follows from the word ‘{word}’."));
            }
        }
    }
    if says.gender.basis == Basis::Default {
        says.gender = by_name(words);
    }
    says
}

fn by_name(words: &[String]) -> Fact<Gender> {
    if words.len() > 1 && words.last().is_some_and(|word| word == "kun") {
        return inferred(Gender::Male, "Boys are called ‘-kun’, girls hardly ever.".to_owned());
    }
    // The first name that is known decides: "Rose" in "James Rose" is a family name.
    if let Some((word, whose)) = words.iter().find_map(|word| Some((word, look_up(word)?))) {
        let name = capitalised(word);
        return match whose {
            Whose::Woman => inferred(Gender::Female, format!("‘{name}’ is usually a woman's name.")),
            Whose::Man => inferred(Gender::Male, format!("‘{name}’ is usually a man's name.")),
            Whose::Either => Fact { why: format!("‘{name}’ can be anybody's name."), ..Fact::default() },
        };
    }
    let by_ending = words.iter().filter(|word| word.len() >= SHORTEST).find_map(|word| {
        let japanese = JAPANESE_ENDINGS.iter().filter(|_| is_japanese(word));
        japanese.chain(&EUROPEAN_ENDINGS).find(|(ending, _)| word.ends_with(ending))
    });
    by_ending.map_or_else(Fact::default, |(ending, gender)| {
        let whose = if *gender == Gender::Female { "women's" } else { "men's" };
        inferred(*gender, format!("Names that end in ‘-{ending}’ are nearly always {whose}."))
    })
}

/// Whether a word consists of Japanese syllables in Latin letters: every consonant has a vowel after it, but
/// for n and for those that are doubled or belong together, such as sh and ry.
fn is_japanese(word: &str) -> bool {
    const SYLLABLES: [&str; 3] = ["sh", "ch", "ts"];
    let is_vowel = |letter: char| "aiueo".contains(letter);
    let mut rest = word;
    while let Some(first) = rest.chars().next() {
        if is_vowel(first) {
            rest = &rest[1..];
            continue;
        }
        if !"kstnhmyrwgzdbpjfc".contains(first) {
            return false;
        }
        let onset = if SYLLABLES.iter().any(|onset| rest.starts_with(onset)) { 2 } else { 1 };
        let after = &rest[onset..];
        let after = after.strip_prefix('y').filter(|_| onset == 1 && first != 'y').unwrap_or(after);
        match after.chars().next() {
            Some(next) if is_vowel(next) && first != 'c' => rest = &after[1..],
            Some(next) if is_vowel(next) && onset == 2 => rest = &after[1..],
            // A doubled consonant, or n at the end of a syllable.
            Some(next) if next == first || first == 'n' => rest = &rest[1..],
            None if first == 'n' => rest = after,
            _ => return false,
        }
    }
    true
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What the game itself writes on the plate is no guess.
pub(super) const fn documented<T>(value: T, why: String) -> Fact<T> {
    Fact { value, basis: Basis::Documented, why }
}

fn inferred<T>(value: T, why: String) -> Fact<T> {
    Fact { value, basis: Basis::Inferred, why }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gender(name: &str) -> Gender {
        listen_to(name).gender.value
    }

    #[test]
    fn names_that_say_whose_they_are() {
        for name in
            ["Emma", "Hanako Mori", "Mori Hanako", "Ayaka", "Mrs. Vale", "Colette", "Kasumi-chan", "Zoë"]
        {
            assert_eq!(gender(name), Gender::Female, "{name}");
        }
        for name in ["Oliver", "Akihiko", "Ryuunosuke", "Kentarou", "Mr. Vale", "Mori Shouhei", "Vale-kun"] {
            assert_eq!(gender(name), Gender::Male, "{name}");
        }
    }

    #[test]
    fn names_that_could_be_anybodys_stay_open() {
        for name in
            ["Yuki", "Alex", "Rin", "Makoto", "Kaneko", "Tanaka", "Marko", "Xeltharion", "Vale", "Riley"]
        {
            assert_eq!(listen_to(name).gender.basis, Basis::Default, "{name}");
        }
        assert_eq!(listen_to("Alex").gender.why, "‘Alex’ can be anybody's name.");
    }

    #[test]
    fn words_say_who_somebody_is_and_how_old() {
        for (name, gender, age) in [
            ("Old Man", Gender::Male, AgeGroup::Old),
            ("Little Girl", Gender::Female, AgeGroup::Child),
            ("Girl A", Gender::Female, AgeGroup::Teen),
            ("Mira's Mother", Gender::Female, AgeGroup::Middle),
            ("Girl's Grandfather", Gender::Male, AgeGroup::Old),
            ("Teacher", Gender::Unknown, AgeGroup::Middle),
        ] {
            let says = listen_to(name);
            assert_eq!((says.gender.value, says.age.value), (gender, age), "{name}");
        }
        assert_eq!(gender("Woman in the King's Coat"), Gender::Female);
    }

    #[test]
    fn every_guess_gives_its_reason() {
        assert_eq!(listen_to("Hanako").gender.why, "Names that end in ‘-ko’ are nearly always women's.");
        assert_eq!(listen_to("Emma Vale").gender.why, "‘Emma’ is usually a woman's name.");
    }

    #[test]
    fn a_mask_is_not_a_name() {
        for mask in ["???", "？？？", "…", "Unknown", ""] {
            assert!(is_mask(mask), "{mask}");
        }
        assert!(!is_mask("Unknown Woman"));
        assert!(!is_mask("M"));
    }
}
