//! Pronunciations written with ordinary letters: 'shi-VAWN', 'hur-MY-uh-nee'.
//!
//! People see this and may type it, and voices that take only text are given it. Every sound has one
//! spelling, so what is written here can be read back.

use super::{
    phone::{Phone, Sound, Stress, Word, stressed},
    syllables::syllables,
};

/// Writes the sounds of a word, the stressed syllable in capitals.
pub fn respell(word: &[Phone]) -> String {
    let parts = syllables(word);
    let several = parts.len() > 1;
    let written = parts.iter().map(|part| {
        let letters = letters_of(part);
        let is_main = part.iter().any(|phone| phone.stress == Stress::Main);
        if several && is_main { letters.to_uppercase() } else { letters }
    });
    written.collect::<Vec<_>>().join("-")
}

fn letters_of(syllable: &[Phone]) -> String {
    let consonants = |phones: &[Phone]| phones.iter().map(|phone| consonant(phone.sound)).collect::<String>();
    let Some(at) = syllable.iter().position(|phone| phone.is_vowel()) else { return consonants(syllable) };
    let vowel = syllable[at].sound;
    let (mut onset, mut coda) = (consonants(&syllable[..at]), &syllable[at + 1..]);
    let followed_by_r = coda.first().is_some_and(|phone| phone.sound == "r");
    let middle = match vowel {
        "ɑː" if followed_by_r => "ar",
        "ɔː" if followed_by_r => "or",
        "ə" if followed_by_r => "er",
        "aɪ" if followed_by_r && onset.is_empty() => "eyer",
        "aɪ" if followed_by_r => "yr",
        "aʊ" if followed_by_r => "owr",
        "aɪ" if onset.is_empty() => "eye",
        "ɪ" if !coda.is_empty() => "i",
        "ɛ" if !coda.is_empty() => "e",
        "ʌ" if !coda.is_empty() => "u",
        // Those that end with an r have it already: "air", "eer", "oor", "ur".
        _ => vowel_letters(vowel),
    };
    if followed_by_r && middle.ends_with('r') {
        coda = &coda[1..];
    }
    if onset.ends_with('g') && middle.starts_with(['e', 'i', 'y']) {
        onset.push('h');
    }
    // 'cass' is not 'caz'.
    let tail = if coda.len() == 1 && coda[0].sound == "s" { "ss".to_owned() } else { consonants(coda) };
    onset + middle + &tail
}

fn vowel_letters(vowel: Sound) -> &'static str {
    match vowel {
        "iː" | "i" => "ee",
        "ɪ" => "ih",
        "ɛ" => "eh",
        "æ" => "a",
        "ɑː" => "ah",
        "ɒ" => "o",
        "ɔː" => "aw",
        "ʊ" => "uu",
        "uː" | "u" => "oo",
        "ɜː" => "ur",
        "eɪ" => "ay",
        "aɪ" => "y",
        "ɔɪ" => "oy",
        "aʊ" => "ow",
        "oʊ" => "oh",
        "ɛə" => "air",
        "ɪə" => "eer",
        "ʊə" => "oor",
        "ɒ̃" => "on",
        "æ̃" => "an",
        _ => "uh",
    }
}

fn consonant(sound: Sound) -> &'static str {
    match sound {
        "ɡ" => "g",
        "ŋ" => "ng",
        "θ" => "th",
        "ð" => "dh",
        "ʃ" => "sh",
        "ʒ" => "zh",
        "j" => "y",
        "tʃ" => "ch",
        "dʒ" => "j",
        "x" => "kh",
        same => same,
    }
}

const ONSET: &[(&str, &[Sound])] = &[
    ("ch", &["tʃ"]),
    ("sh", &["ʃ"]),
    ("th", &["θ"]),
    ("dh", &["ð"]),
    ("zh", &["ʒ"]),
    ("kh", &["x"]),
    ("gh", &["ɡ"]),
    ("wh", &["w"]),
    ("ng", &["ŋ"]),
    ("p", &["p"]),
    ("b", &["b"]),
    ("t", &["t"]),
    ("d", &["d"]),
    ("k", &["k"]),
    ("g", &["ɡ"]),
    ("m", &["m"]),
    ("n", &["n"]),
    ("f", &["f"]),
    ("v", &["v"]),
    ("s", &["s"]),
    ("z", &["z"]),
    ("h", &["h"]),
    ("l", &["l"]),
    ("r", &["r"]),
    ("w", &["w"]),
    ("y", &["j"]),
    ("j", &["dʒ"]),
];
const CODA: &[(&str, &[Sound])] = &[
    ("tch", &["tʃ"]),
    ("ss", &["s"]),
    ("ck", &["k"]),
    ("ff", &["f"]),
    ("ll", &["l"]),
    ("nk", &["ŋ", "k"]),
    ("rr", &["r"]),
];
const MIDDLE: &[(&str, &[Sound])] = &[
    ("eyer", &["aɪ", "ə", "r"]),
    ("eye", &["aɪ"]),
    ("igh", &["aɪ"]),
    ("yr", &["aɪ", "ə", "r"]),
    ("owr", &["aʊ", "ə", "r"]),
    ("air", &["ɛə", "r"]),
    ("eer", &["ɪə", "r"]),
    ("oor", &["ʊə", "r"]),
    ("ar", &["ɑː", "r"]),
    ("or", &["ɔː", "r"]),
    ("ur", &["ɜː", "r"]),
    ("er", &["ə", "r"]),
    ("ee", &["iː"]),
    ("ih", &["ɪ"]),
    ("eh", &["ɛ"]),
    ("ah", &["ɑː"]),
    ("aw", &["ɔː"]),
    ("uh", &["ʌ"]),
    ("uu", &["ʊ"]),
    ("oo", &["uː"]),
    ("ay", &["eɪ"]),
    ("oy", &["ɔɪ"]),
    ("ow", &["aʊ"]),
    ("oh", &["oʊ"]),
    ("i", &["ɪ"]),
    ("e", &["ɛ"]),
    ("a", &["æ"]),
    ("o", &["ɒ"]),
    ("u", &["ʌ"]),
    ("y", &["aɪ"]),
];

/// Reads what [`respell`] writes, or what somebody types who follows its key. Only what is divided by
/// hyphens counts, or a single syllable in capitals: 'Shivawn' is somebody's own way to write it.
pub(crate) fn read(written: &str) -> Option<Word> {
    let parts: Vec<&str> = written.split('-').collect();
    let alone = parts.len() == 1;
    let is_loud = |part: &str| part.len() > 1 && part.chars().all(|letter| letter.is_ascii_uppercase());
    if alone && !is_loud(written) {
        return None;
    }
    let mut word = Word::new();
    for part in parts {
        word.extend(syllable(&part.to_lowercase(), is_loud(part))?);
    }
    Some(stressed(word))
}

fn syllable(letters: &str, is_stressed: bool) -> Option<Word> {
    let (onset, rest) = consonants_at(letters, &[ONSET]);
    // 'yoo' begins with a consonant, 'y' alone is the vowel of 'my': give letters back until it works out.
    (0..=onset.len()).rev().find_map(|count| {
        let given_back: usize = onset[count..].iter().map(|(written, _)| written.len()).sum();
        let rest = &letters[letters.len() - rest.len() - given_back..];
        MIDDLE.iter().find_map(|(written, middle)| {
            let (coda, left) = consonants_at(rest.strip_prefix(written)?, &[CODA, ONSET]);
            left.is_empty().then(|| assembled(&onset[..count], middle, &coda, is_stressed))
        })
    })
}

type Entry = (&'static str, &'static [Sound]);

/// The consonants with which the letters begin, and the letters after them.
fn consonants_at<'a>(mut letters: &'a str, tables: &[&'static [Entry]]) -> (Vec<Entry>, &'a str) {
    let mut found = Vec::new();
    while let Some(entry) =
        tables.iter().flat_map(|table| table.iter()).find(|(written, _)| letters.starts_with(written))
    {
        letters = &letters[entry.0.len()..];
        found.push(*entry);
    }
    (found, letters)
}

fn assembled(onset: &[Entry], middle: &[Sound], coda: &[Entry], is_stressed: bool) -> Word {
    let first = match middle[0] {
        "ʌ" if !is_stressed => "ə",
        "iː" if !is_stressed && coda.is_empty() => "i",
        "ə" if is_stressed => "ɜː",
        other => other,
    };
    let stress = if is_stressed { Stress::Main } else { Stress::None };
    let plain = |entries: &[Entry]| {
        entries
            .iter()
            .flat_map(|(_, sounds)| sounds.iter().map(|sound| Phone::plain(sound)))
            .collect::<Word>()
    };
    let mut word = plain(onset);
    word.push(Phone::new(first, stress));
    word.extend(middle[1..].iter().map(|sound| Phone::plain(sound)));
    word.extend(plain(coda));
    word
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::{known, written};

    #[test]
    fn sounds_are_written_with_ordinary_letters() {
        for (ipa, respelt) in [
            ("ʃɪˈvɔːn", "shih-VAWN"),
            ("hərˈmaɪəni", "her-MY-uh-nee"),
            ("ˈkiːvə", "KEE-vuh"),
            ("ˌpɪkəˈdɪli", "pik-uh-DIL-ee"),
            ("ɡɛs", "ghess"),
        ] {
            assert_eq!(respell(&known(ipa)), respelt);
        }
    }

    #[test]
    fn what_is_written_can_be_read_back() {
        for ipa in ["ʃɪˈvɔːn", "ˈkiːvə", "ˌkɑːˈɛdeɪ", "ˈjuːki", "tʃɑːn", "ˈmaɪkəl"] {
            let word = known(ipa);
            let respelt = respell(&word);
            let respelt = if respelt.contains('-') { respelt } else { respelt.to_uppercase() };
            let again = read(&respelt).unwrap();
            assert_eq!(respell(&again), respell(&word), "{respelt}: {}", written(&again));
        }
    }

    #[test]
    fn a_spelling_of_ones_own_is_not_taken_for_a_respelling() {
        assert_eq!(read("Shivawn"), None);
        assert_eq!(read("sh-xq"), None);
    }
}
