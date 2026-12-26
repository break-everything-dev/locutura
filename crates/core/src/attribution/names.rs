//! Whose name it is that a game shows, although games write names in many ways and recognisers misread
//! them.

use crate::text::{Letters, closes, has_words, is_title, may_be_name, opens};
use crate::{Character, CharacterId};

/// What a name plate says about who speaks.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Match<'a> {
    /// Somebody of the cast.
    Known(&'a Character),
    /// Somebody whom the profile does not know. The name is cleaned.
    Stranger(String),
}

/// What stands where the names stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnPlate<'a> {
    /// Something that looks like a name.
    Name,
    /// Something that could be one, such as "Voice from the radio", in a place where names have been seen.
    Perhaps,
    /// A sentence, or a part of one.
    Text(&'a str),
    /// Numbers and signs.
    Nothing,
}

/// Judges what stands there. `has_place` is whether the name plate of the game is known. Otherwise it is only
/// a line that stands apart from the others.
pub(super) fn on_plate(name: &str, has_place: bool) -> OnPlate<'_> {
    /// Nobody writes more on a plate.
    const WORDS: usize = 5;
    const LETTERS: usize = 32;

    let name = name.trim();
    let hides = name.contains(['?', '？']) && !has_words(name);
    if may_be_name(name) || hides {
        return OnPlate::Name;
    }
    if !name.chars().any(char::is_alphabetic) {
        return OnPlate::Nothing;
    }
    let is_short = name.split_whitespace().count() <= WORDS && name.chars().count() <= LETTERS;
    let ends_like_text = name.ends_with(['.', ',', ';', '!', '…', '-', '—', '"', '”']);
    if has_place && is_short && !ends_like_text { OnPlate::Perhaps } else { OnPlate::Text(name) }
}

/// Finds the character. The first of these that fits decides:
///
/// 1. the name or an alias as it is, but for case, spaces and decorations;
/// 2. the same without titles and honorifics;
/// 3. a part of a full name ("Ada" for "Ada Okoro"), if it fits one character only;
/// 4. a name with a misread letter, or two in long names. Names of up to three letters have to be right.
///    If two characters are equally near, whoever comes first in `recent` is meant;
/// 5. the first person of several ("Ada & Ben"), since one voice has to say it.
///
/// `recent` are the characters who have spoken, the last one first.
pub(super) fn find<'a>(cast: &'a [Character], name: &str, recent: &[CharacterId]) -> Match<'a> {
    let plain = cleaned(name);
    if !has_words(&plain) {
        // "???" may be anybody. Who has it as an alias is a secret that the voice must not tell, so it is
        // somebody of their own.
        let unknown = cast.iter().find(|person| !has_words(&person.name));
        return unknown.map_or_else(|| Match::Stranger("???".to_owned()), Match::Known);
    }
    if let Some(known) = find_one(cast, &plain, recent) {
        return Match::Known(known);
    }
    let first_known = several(&plain).find_map(|one| find_one(cast, one, recent));
    first_known.map_or_else(|| Match::Stranger(calmed(&plain)), Match::Known)
}

fn find_one<'a>(cast: &'a [Character], plain: &str, recent: &[CharacterId]) -> Option<&'a Character> {
    let (wanted, id) = (key(plain), CharacterId::from_name(plain));
    let exact = cast.iter().find(|person| person.id == id || names(person).any(|name| key(name) == wanted));
    if exact.is_some() {
        return exact;
    }
    let short = without_titles(plain);
    let only = |fits: &dyn Fn(&str) -> bool| {
        let mut fitting = cast.iter().filter(|person| names(person).any(fits));
        fitting.next().filter(|_| fitting.next().is_none())
    };
    only(&|name| key(&without_titles(name)) == key(&short))
        .or_else(|| only(&|name| is_part(&short, name)))
        .or_else(|| nearest(cast, plain, recent))
}

/// The names of a character that may be compared. Those without letters tell nothing.
fn names(person: &Character) -> impl Iterator<Item = &str> {
    std::iter::once(&person.name).chain(&person.aliases).map(String::as_str).filter(|name| has_words(name))
}

/// Letters and digits in lower case.
fn key(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether all words of `short` are in `full`, in any order.
fn is_part(short: &str, full: &str) -> bool {
    let full: Vec<_> = full.split_whitespace().map(key).collect();
    let mut words = short.split_whitespace().map(key).filter(|word| !word.is_empty()).peekable();
    words.peek().is_some() && words.all(|word| full.contains(&word))
}

fn nearest<'a>(cast: &'a [Character], plain: &str, recent: &[CharacterId]) -> Option<&'a Character> {
    let read = Letters::of(plain);
    let near = |person: &Character| {
        let distances = names(person).map(|name| {
            let written = Letters::of(name);
            let forgiven = match written.count().max(read.count()) {
                0..=3 => 0,
                4..=7 => 1,
                _ => 2,
            };
            Some(written.distance(&read)).filter(|&distance| distance <= forgiven)
        });
        let rank = recent.iter().position(|id| *id == person.id).unwrap_or(usize::MAX);
        distances.flatten().min().map(|distance| (distance, rank))
    };
    let mut candidates: Vec<_> = cast.iter().filter_map(|person| Some((near(person)?, person))).collect();
    candidates.sort_by_key(|(near, _)| *near);
    match candidates.as_slice() {
        [] => None,
        // Equally near and equally long silent: a guess would give somebody a wrong voice.
        [(first, _), (second, _), ..] if first == second => None,
        [(_, person), ..] => Some(person),
    }
}

/// Without decorations and without what is said about the way of speaking: "【Ada】" and
/// "Ada (whispering)" are "Ada".
pub(super) fn cleaned(name: &str) -> String {
    let decorates = |c: char| !c.is_alphanumeric() && c != '?' && c != '？';
    let name = name.trim_matches(decorates_or_bracket);
    let remark = name.find(['(', '（', '[', '<']).filter(|&at| has_words(&name[..at]));
    let name = remark.map_or(name, |at| &name[..at]);
    // A full stop at the end belongs to it in "Ben Jr.", but nobody misses it there.
    name.trim_matches(decorates).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decorates_or_bracket(c: char) -> bool {
    opens(c)
        || closes(c)
        || c.is_whitespace()
        || matches!(c, '<' | '>' | '〔' | '〕' | '〈' | '〉' | '-' | '—' | '~')
}

/// "Dr. Ade" and "Ade-san" without what is not the name. A title alone, such as "Captain", stays.
fn without_titles(name: &str) -> String {
    const BEFORE: &[&str] = &[
        "miss",
        "sir",
        "lady",
        "lord",
        "professor",
        "doctor",
        "captain",
        "officer",
        "master",
        "mister",
        "madam",
        "madame",
        "aunt",
        "uncle",
        "king",
        "queen",
        "prince",
        "princess",
        "sergeant",
        "father",
        "sister",
        "brother",
    ];
    const BEHIND: &[&str] = &["san", "kun", "chan", "sama", "senpai", "sensei", "dono"];
    let is_title = |word: &str| is_title(word) || BEFORE.contains(&word.to_lowercase().as_str());
    let mut words: Vec<&str> = name.split_whitespace().collect();
    while words.len() > 1 && is_title(words[0]) {
        words.remove(0);
    }
    let mut short = words.join(" ");
    if let Some((name, honorific)) = short.rsplit_once(['-', ' '])
        && BEHIND.contains(&honorific.to_lowercase().as_str())
        && has_words(name)
    {
        short = name.to_owned();
    }
    short
}

/// The parts of "Ada & Ben", "Ada and Ben", "Ada/Ben" and "Ada, Ben".
fn several(name: &str) -> impl Iterator<Item = &str> {
    let parts = name.split(['&', '/', '+', ',', '＆', '、']).flat_map(|part| part.split(" and "));
    parts.map(str::trim).filter(|part| has_words(part))
}

/// "ADA OKORO" as people write it.
fn calmed(name: &str) -> String {
    if name.chars().any(char::is_lowercase) || name.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return name.to_owned();
    }
    let capitalised = name.split(' ').map(|word| {
        let mut letters = word.chars();
        letters.next().into_iter().chain(letters.flat_map(char::to_lowercase)).collect::<String>()
    });
    capitalised.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast(names: &[(&str, &[&str])]) -> Vec<Character> {
        let person = |(name, aliases): &(&str, &[&str])| Character {
            aliases: aliases.iter().map(|&alias| alias.to_owned()).collect(),
            ..Character::named(name)
        };
        names.iter().map(person).collect()
    }

    fn who(cast: &[Character], name: &str) -> String {
        match find(cast, name, &[]) {
            Match::Known(person) => person.id.0.clone(),
            Match::Stranger(name) => format!("new: {name}"),
        }
    }

    #[test]
    fn a_name_is_known_however_it_is_written() {
        let cast = cast(&[("Ada Okoro", &["Mum"]), ("Benedict", &[]), ("Mia", &[])]);
        for name in [
            "Ada Okoro",
            "ADA OKORO",
            "【Ada  Okoro】",
            "Ada",
            "Dr. Okoro",
            "Ada-san",
            "mum",
            "Ada (whispering)",
            "- Ada -",
        ] {
            assert_eq!(who(&cast, name), "ada-okoro", "{name}");
        }
        assert_eq!(who(&cast, "Benedict:"), "benedict");
    }

    #[test]
    fn misread_letters_are_forgiven_in_proportion() {
        let cast = cast(&[("Benedict", &[]), ("Lucia", &[]), ("Mia", &[])]);
        assert_eq!(who(&cast, "Bcnedlct"), "benedict");
        assert_eq!(who(&cast, "Lucla"), "lucia");
        assert_eq!(who(&cast, "Lucio"), "lucia");
        assert_eq!(who(&cast, "MIa"), "mia");
        assert_eq!(who(&cast, "Mio"), "new: Mio", "three letters are too few to guess");
    }

    #[test]
    fn who_spoke_last_is_meant_if_two_are_equally_near() {
        let cast = cast(&[("Maria", &[]), ("Marie", &[])]);
        assert_eq!(who(&cast, "Mario"), "new: Mario");
        let recent = [CharacterId::from_name("Marie")];
        assert_eq!(find(&cast, "Mario", &recent), Match::Known(&cast[1]));
    }

    #[test]
    fn a_part_of_two_names_is_nobody() {
        let cast = cast(&[("Ada Okoro", &[]), ("Ben Okoro", &[])]);
        assert_eq!(who(&cast, "Okoro"), "new: Okoro");
        assert_eq!(who(&cast, "Ben"), "ben-okoro");
    }

    #[test]
    fn of_several_the_first_who_is_known_speaks() {
        let cast = cast(&[("Ada", &[]), ("Ben", &[])]);
        assert_eq!(who(&cast, "Ben & Ada"), "ben");
        assert_eq!(who(&cast, "Tom and Ada"), "ada");
        assert_eq!(who(&cast, "Salt & Pepper"), "new: Salt & Pepper");
    }

    #[test]
    fn three_question_marks_do_not_give_anybody_away() {
        let cast = cast(&[("Ada", &["???"])]);
        assert_eq!(who(&cast, "???"), "new: ???");
        assert_eq!(who(&cast, "？？？"), "new: ???");
        let cast = [cast, vec![Character::named("???")]].concat();
        assert_eq!(who(&cast, "???"), "unknown", "it is always the same nobody");
    }

    #[test]
    fn a_stranger_keeps_a_readable_name() {
        assert_eq!(who(&[], "OLD GUARD"), "new: Old Guard");
        assert_eq!(who(&[], "Guard 2 (shouting)"), "new: Guard 2");
    }
}
