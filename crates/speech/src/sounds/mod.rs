//! How words sound.
//!
//! ```text
//! word ──► dictionary ──► Japanese spelling ──► its parts ──► a guess ──► sounds
//!          (125,000)      (names)               (known + ending)          │
//!                                       respelling 'kah-EH-day' ◄─────────┴──► notation of a voice
//! ```

pub(crate) mod accent;
pub(crate) mod dictionary;
mod guess;
pub(crate) mod ipa;
mod japanese;
pub(crate) mod kokoro;
pub(crate) mod letters;
pub(crate) mod parts;
pub(crate) mod phone;
pub(crate) mod respelling;
mod sayable;
mod syllables;

pub(crate) use phone::{Phone, Stress, Word};

/// Whether somebody has said how the word sounds, or how sure we can be if nobody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Certainty {
    /// It is in the dictionary, or made of words that are.
    Known,
    /// Its spelling follows the rules of a language.
    ByRule,
    /// It only looks like other words.
    Guessed,
}

/// Unpacks the dictionary and learns from it how letters are said, so that no line has to wait for that.
pub(crate) fn warm_up() {
    let _ = guess::guess("warm");
}

/// How a word is said. Every word gets an answer, and it is never the names of its letters.
///
/// Only letters, in any case, and apostrophes.
pub(crate) fn sounds_of(word: &str) -> (Word, Certainty) {
    let plain = in_plain_letters(word);
    if let Some(sounds) = dictionary::look_up(&plain).filter(|_| has_vowel(&plain)) {
        return (sounds, Certainty::Known);
    }
    if let Some(sounds) = parts::contracted(&plain) {
        return (sounds, Certainty::Known);
    }
    if let Some(sounds) = japanese::read(&plain) {
        return (sounds, Certainty::ByRule);
    }
    if let Some(sounds) = parts::derived(&plain) {
        return (sounds, Certainty::Known);
    }
    let letters: String = plain.chars().filter(char::is_ascii_lowercase).collect();
    let guess = if has_vowel(&letters) { guess::guess(&letters) } else { None };
    let sounds = guess.unwrap_or_else(|| letters.chars().filter_map(usual_sound).map(Phone::plain).collect());
    (sayable::made_sayable(&sounds), Certainty::Guessed)
}

fn has_vowel(word: &str) -> bool {
    word.contains(['a', 'e', 'i', 'o', 'u', 'y'])
}

/// The dictionary would teach to name the letters of a word without a vowel: it has 'mr' and 'tv'.
const fn usual_sound(letter: char) -> Option<phone::Sound> {
    Some(match letter {
        'b' => "b",
        'c' | 'k' | 'q' | 'x' => "k",
        'd' => "d",
        'f' => "f",
        'g' => "ɡ",
        'h' => "h",
        'j' => "dʒ",
        'l' => "l",
        'm' => "m",
        'n' => "n",
        'p' => "p",
        'r' => "r",
        's' => "s",
        't' => "t",
        'v' => "v",
        'w' => "w",
        'z' => "z",
        _ => return None,
    })
}

/// Small letters without accents, written as English does. Long vowels of Japanese names stay long.
fn in_plain_letters(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    for letter in word.chars().flat_map(char::to_lowercase) {
        match letter {
            'a'..='z' => plain.push(letter),
            '\'' | '’' | 'ʼ' => plain.push('\''),
            'ā' => plain.push_str("aa"),
            'ī' => plain.push_str("ii"),
            'ū' => plain.push_str("uu"),
            'ē' => plain.push_str("ee"),
            'ō' => plain.push_str("ou"),
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ą' | 'ă' => plain.push('a'),
            'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ě' => plain.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ı' => plain.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ő' => plain.push('o'),
            'ù' | 'ú' | 'û' | 'ü' | 'ű' | 'ů' => plain.push('u'),
            'ý' | 'ÿ' => plain.push('y'),
            'æ' => plain.push_str("ae"),
            'œ' => plain.push_str("oe"),
            'ß' => plain.push_str("ss"),
            'ç' => plain.push('s'),
            'ñ' | 'ń' => plain.push_str("ny"),
            'š' | 'ś' | 'ş' | 'ș' => plain.push_str("sh"),
            'č' | 'ć' => plain.push_str("ch"),
            'ž' | 'ź' | 'ż' => plain.push_str("zh"),
            'ł' => plain.push('l'),
            'ř' => plain.push('r'),
            'đ' | 'ď' => plain.push('d'),
            'ð' | 'þ' => plain.push_str("th"),
            'ť' | 'ț' | 'ţ' => plain.push('t'),
            _ => {}
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(word: &str) -> (String, Certainty) {
        let (sounds, certainty) = sounds_of(word);
        (ipa::written(&sounds), certainty)
    }

    #[test]
    fn whoever_knows_best_is_asked_first() {
        assert_eq!(said("Lantern"), ("lˈæntərn".into(), Certainty::Known));
        assert_eq!(said("Kaede"), ("kɑːˈɛdeɪ".into(), Certainty::ByRule));
        assert_eq!(said("Shōta"), ("ʃˈoʊtə".into(), Certainty::ByRule));
        assert_eq!(said("Quorvath").1, Certainty::Guessed);
    }

    #[test]
    fn everything_that_has_a_letter_can_be_said() {
        for word in ["Xyzzyq", "krk", "Mxyzptlk", "Þór", "zzz", "Ng"] {
            assert!(sounds_of(word).0.iter().any(|phone| phone.is_vowel()), "{word}");
        }
    }

    /// Every name of the list, and how it is said if that is known to be right.
    fn names() -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
        let lines = include_str!("../../tests/lines/names.tsv").lines();
        lines.filter(|line| !line.starts_with('#')).map(|line| match line.split_once('\t') {
            Some((name, sounds)) => (name, Some(sounds)),
            None => (line, None),
        })
    }

    #[test]
    fn names_that_are_said_right_stay_right() {
        for (name, sounds) in names() {
            assert!(sounds.is_none_or(|sounds| said(name).0 == sounds), "{name}: {}", said(name).0);
        }
    }

    #[test]
    fn no_name_is_read_letter_by_letter() {
        for (name, _) in names() {
            let sounds = sounds_of(name).0;
            let syllables = sounds.iter().filter(|phone| phone.is_vowel()).count();
            assert!(sounds != letters::spelt_out(name, false), "{name}");
            assert!(syllables <= name.chars().count().div_ceil(2) + 1, "{name}: {}", said(name).0);
        }
    }
}
