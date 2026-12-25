//! Reads phonetic script the way people, dictionaries and language models write it.

use super::phone::{CONSONANTS, Phone, Sound, Stress, VOWELS, Word, stressed};

/// Other ways to write a sound, and foreign sounds with what English readers make of them. Longer signs come
/// first where they begin alike; see [`sign_at`].
const ALIKE: &[(&str, &[Sound])] = &[
    ("ɹ", &["r"]),
    ("ɾ", &["t"]),
    ("ɻ", &["r"]),
    ("ʁ", &["r"]),
    ("ʀ", &["r"]),
    ("g", &["ɡ"]),
    ("ɫ", &["l"]),
    ("ʎ", &["l", "j"]),
    ("ɲ", &["n", "j"]),
    ("ɬ", &["l"]),
    ("ç", &["h"]),
    ("χ", &["x"]),
    ("ħ", &["h"]),
    ("ɦ", &["h"]),
    ("ʍ", &["w"]),
    ("hw", &["w"]),
    ("ɣ", &["ɡ"]),
    ("β", &["v"]),
    ("ɸ", &["f"]),
    ("c", &["k"]),
    ("q", &["k"]),
    ("ʔ", &[]),
    ("ʕ", &[]),
    ("ɕ", &["ʃ"]),
    ("ʑ", &["ʒ"]),
    ("ʂ", &["ʃ"]),
    ("ʐ", &["ʒ"]),
    ("ɖ", &["d"]),
    ("ʈ", &["t"]),
    ("ɳ", &["n"]),
    ("ɴ", &["n"]),
    ("ɭ", &["l"]),
    ("ʋ", &["v"]),
    ("ɱ", &["m"]),
    ("ʧ", &["tʃ"]),
    ("ʤ", &["dʒ"]),
    ("ʦ", &["t", "s"]),
    ("ʣ", &["d", "z"]),
    ("ʨ", &["tʃ"]),
    ("ʥ", &["dʒ"]),
    ("tɕ", &["tʃ"]),
    ("dʑ", &["dʒ"]),
    ("tʂ", &["tʃ"]),
    ("dʐ", &["dʒ"]),
    ("e", &["ɛ"]),
    ("a", &["æ"]),
    ("aː", &["ɑː"]),
    ("ɑ", &["ɑː"]),
    ("ɐ", &["ʌ"]),
    ("ɔ", &["ɒ"]),
    ("o", &["oʊ"]),
    ("oː", &["oʊ"]),
    ("eː", &["eɪ"]),
    ("ɛː", &["ɛə"]),
    ("æː", &["æ"]),
    ("əʊ", &["oʊ"]),
    ("ɔʊ", &["oʊ"]),
    ("ɒː", &["ɔː"]),
    ("ɚ", &["ə", "r"]),
    ("ɝ", &["ɜː", "r"]),
    ("ɝː", &["ɜː", "r"]),
    ("ɜ", &["ɜː"]),
    ("ɨ", &["ɪ"]),
    ("ᵻ", &["ɪ"]),
    ("ɵ", &["ə"]),
    ("ʉ", &["uː"]),
    ("ʉː", &["uː"]),
    ("y", &["uː"]),
    ("yː", &["uː"]),
    ("ø", &["ɜː"]),
    ("øː", &["ɜː"]),
    ("œ", &["ɜː"]),
    ("œː", &["ɜː"]),
    ("ɤ", &["ʌ"]),
    ("ɯ", &["uː"]),
    ("ɞ", &["ɜː"]),
    ("ɪː", &["iː"]),
    ("əː", &["ɜː"]),
    ("ʌː", &["ɑː"]),
    ("ʊː", &["uː"]),
    ("ai", &["aɪ"]),
    ("ɑɪ", &["aɪ"]),
    ("ɑi", &["aɪ"]),
    ("au", &["aʊ"]),
    ("ɑʊ", &["aʊ"]),
    ("æʊ", &["aʊ"]),
    ("oi", &["ɔɪ"]),
    ("ɔi", &["ɔɪ"]),
    ("ɒɪ", &["ɔɪ"]),
    ("oɪ", &["ɔɪ"]),
    ("ei", &["eɪ"]),
    ("ɛɪ", &["eɪ"]),
    ("ou", &["oʊ"]),
    ("eə", &["ɛə"]),
    ("ᵊ", &["ə"]),
    ("ɑ̃", &["ɒ̃"]),
    ("ɔ̃", &["ɒ̃"]),
    ("õ", &["ɒ̃"]),
    ("ã", &["ɒ̃"]),
    ("ɛ̃", &["æ̃"]),
    ("ẽ", &["æ̃"]),
    ("œ̃", &["æ̃"]),
    ("ɜ̃", &["æ̃"]),
];
/// Marks that say more than an English voice can make use of, and signs that divide syllables.
const IGNORED: &str = "\u{361}\u{35c}\u{329}\u{32f}\u{32a}\u{325}\u{30a}\u{330}\u{324}ʰʷʲˠˤⁿˑ‿().‧·|‖-";
const LONGEST_SIGN: usize = 3;

/// The words of a piece of phonetic script, or nothing if something in it is no sign for a sound: then it
/// is not phonetic script but, most likely, an ordinary word.
pub(crate) fn parse(script: &str) -> Option<Vec<Word>> {
    let plain = script.trim().trim_matches(['/', '[', ']']);
    let words: Option<Vec<Word>> = plain.split_whitespace().map(word).collect();
    words.filter(|words| !words.is_empty() && words.iter().all(|word| !word.is_empty()))
}

/// The same for a single word that is known to be right: those in our own tables.
pub(crate) fn known(script: &str) -> Word {
    parse(script).and_then(|words| words.into_iter().next()).unwrap_or_default()
}

fn word(script: &str) -> Option<Word> {
    let signs: Vec<char> = script
        .chars()
        .filter(|sign| !IGNORED.contains(*sign))
        .map(|sign| match sign {
            ':' => 'ː',
            '\'' => 'ˈ',
            ',' => 'ˌ',
            other => other,
        })
        .collect();
    let mut phones = Word::new();
    let (mut at, mut stress) = (0, Stress::None);
    while at < signs.len() {
        match signs[at] {
            'ˈ' => stress = Stress::Main,
            'ˌ' => stress = Stress::Lesser,
            'ː' => {} // A consonant that is held.
            _ => {
                let (length, sounds) = sign_at(&signs[at..])?;
                for &sound in sounds {
                    let phone = Phone::plain(sound);
                    if phone.is_vowel() {
                        phones.push(Phone::new(sound, std::mem::take(&mut stress)));
                    } else {
                        phones.push(phone);
                    }
                }
                at += length;
                continue;
            }
        }
        at += 1;
    }
    give_r_its_vowels(&mut phones);
    Some(stressed(phones))
}

/// The longest sign with which the script goes on, and what it stands for.
fn sign_at(signs: &[char]) -> Option<(usize, &'static [Sound])> {
    (1..=LONGEST_SIGN.min(signs.len())).rev().find_map(|length| {
        let written: String = signs[..length].iter().collect();
        // Read as one vowel only before an r: in 'Maria' and 'Joshua' they are two syllables.
        let before_r = matches!(signs.get(length), Some('r' | 'ɹ'));
        match written.as_str() {
            "iə" if before_r => return Some((length, &["ɪə"] as &[Sound])),
            "uə" if before_r => return Some((length, &["ʊə"])),
            _ => {}
        }
        let own = VOWELS.iter().chain(&CONSONANTS).find(|sound| **sound == written);
        let sounds = own
            .map(std::slice::from_ref)
            .or_else(|| ALIKE.iter().find(|(alike, _)| *alike == written).map(|(_, sounds)| *sounds));
        sounds.map(|sounds| (length, sounds))
    })
}

/// People write 'bear' with the vowel of 'bed'. An r that ends its syllable has vowels of its own.
fn give_r_its_vowels(phones: &mut Word) {
    for at in 0..phones.len().saturating_sub(1) {
        let closes = phones.get(at + 2).is_none_or(|after| !after.is_vowel());
        if phones[at + 1].sound == "r" && closes {
            phones[at].sound = match phones[at].sound {
                "ɛ" | "eɪ" => "ɛə",
                "ɪ" | "iː" | "i" => "ɪə",
                "ʊ" | "uː" => "ʊə",
                "ɒ" => "ɔː",
                other => other,
            };
        }
    }
}

/// Writes the sounds of a word in our own notation, for messages and tests.
#[cfg(test)]
pub(crate) fn written(word: &[Phone]) -> String {
    let mark = |phone: &Phone| match phone.stress {
        Stress::Main => "ˈ",
        Stress::Lesser => "ˌ",
        Stress::None => "",
    };
    word.iter().flat_map(|phone| [mark(phone), phone.sound]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(script: &str) -> String {
        parse(script).unwrap().iter().map(|word| written(word)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn different_ways_to_write_the_same_sounds_are_read_alike() {
        for script in ["/ʃɪˈvɔːn/", "[ʃɪ.ˈvɔːn]", "ʃɪ'vɔ:n"] {
            assert_eq!(read(script), "ʃɪvˈɔːn", "{script}");
        }
        assert_eq!(read("ˈtʃɜɹtʃ"), read("ˈʧɝʧ"));
    }

    #[test]
    fn a_word_without_a_mark_is_stressed_on_its_first_full_vowel() {
        assert_eq!(read("kəˈnɛkt"), "kənˈɛkt");
        assert_eq!(read("kənɛkt"), "kənˈɛkt");
    }

    #[test]
    fn an_r_at_the_end_of_a_syllable_has_vowels_of_its_own() {
        assert_eq!(read("bɛr"), "bˈɛər");
        assert_eq!(read("ˈmɛri"), "mˈɛri");
    }

    #[test]
    fn ordinary_words_are_no_phonetic_script() {
        assert_eq!(parse("Xylophon!"), None);
        assert_eq!(parse(""), None);
    }
}
