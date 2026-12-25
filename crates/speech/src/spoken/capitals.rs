//! Words in capitals: shouting, "STOP", or initials, "FBI".

use super::{Near, Reading, Say, Taught};
use crate::sounds::{dictionary::is_common, letters::spelt_out};

/// Said as a word, although one might take them for initials,
const WORDS: [&str; 9] = ["AWOL", "NASA", "NATO", "ASAP", "RAM", "ROM", "LOL", "SWAT", "PIN"];
/// and letter by letter, although they could be a word.
const LETTERS: [&str; 26] = [
    "AI", "CEO", "CIA", "DIY", "EXP", "FAQ", "FBI", "GI", "HP", "IBM", "ICU", "ID", "IOU", "IQ", "MIA",
    "NPC", "OK", "OVA", "POW", "SOS", "UFO", "UK", "USA", "USB", "VIP", "AM",
];

pub(super) fn read(near: &Near, _: &Taught) -> Option<Reading> {
    let core = near.core();
    // "Plan A", but not "A plan".
    if core == "A" && !near.before().is_empty() && !near.all_capitals {
        return Some(Reading::of([Say::sounding(core, spelt_out(core, false))]));
    }
    let (letters, ending) = match core.strip_suffix("'s").or_else(|| core.strip_suffix('s')) {
        Some(letters) if letters.len() > 1 && is_loud(letters) => (letters, "s"),
        _ => (core, ""),
    };
    // "U.S.A.", "J.K."
    let bare = letters.replace('.', "");
    let is_dotted = letters.contains('.') && letters.split('.').all(|part| part.len() < 2);
    if !(is_loud(&bare) && (bare.len() > 1)) {
        return None;
    }
    let is_word = WORDS.contains(&bare.as_str());
    let are_letters = is_dotted
        || LETTERS.contains(&bare.as_str())
        || !is_word
            && !is_common(&bare.to_lowercase())
            && (has_no_vowel(&bare) || !near.all_capitals)
            && are_initials(&bare);
    if are_letters && bare != "OK" {
        // Letters with hyphens are read as letters by voices that read text, and do not run together.
        let spaced: Vec<String> = bare.chars().map(String::from).collect();
        let mut sounds = spelt_out(&bare, false);
        if !ending.is_empty() {
            sounds = crate::sounds::parts::owning(sounds);
        }
        return Some(Reading::of([Say::sounding(spaced.join("-") + ending_of(ending), sounds)]));
    }
    // A voice that reads text would take capitals for initials.
    let mut quiet = bare.to_lowercase();
    if let Some(first) = quiet.get_mut(..1).filter(|_| near.at == 0 || is_word) {
        first.make_ascii_uppercase();
    }
    Some(Reading { parts: super::spoken(&quiet, &Taught::default()), also: 0, owns_stop: false })
}

const fn ending_of(ending: &str) -> &'static str {
    if ending.is_empty() { "" } else { "'s" }
}

fn is_loud(word: &str) -> bool {
    word.chars().all(|letter| letter.is_ascii_uppercase())
}

fn has_no_vowel(word: &str) -> bool {
    !word.contains(['A', 'E', 'I', 'O', 'U', 'Y'])
}

/// Whether few letters stand together that do not take turns between vowels and consonants, as those of
/// 'NATO' and 'AWOL' do. Five with two vowels among them are a word more often than not, as 'BAFTA' is.
fn are_initials(word: &str) -> bool {
    let is_vowel = |letter: &u8| b"AEIOUY".contains(letter);
    let turns = word.as_bytes().windows(2).all(|pair| is_vowel(&pair[0]) != is_vowel(&pair[1]));
    let most = if word.bytes().filter(|letter| is_vowel(letter)).count() < 2 { 5 } else { 4 };
    (2..=most).contains(&word.len()) && !(word.len() > 2 && turns)
}

#[cfg(test)]
mod tests {
    use super::super::as_text;

    #[test]
    fn shouting_is_read_as_words() {
        assert_eq!(as_text("STOP IT RIGHT NOW!"), "Stop it right now!");
        assert_eq!(as_text("I said NO!"), "I said no!");
        assert_eq!(as_text("GET AWAY FROM KAEDE!"), "Get away from kaede!");
    }

    #[test]
    fn initials_are_named() {
        assert_eq!(as_text("The FBI and the JSDF."), "The F-B-I and the J-S-D-F.");
        assert_eq!(as_text("U.S.A."), "U-S-A.");
        assert_eq!(as_text("Two NPCs."), "Two N-P-C's.");
        assert_eq!(as_text("NASA called."), "Nasa called.");
        assert_eq!(as_text("He won a BAFTA."), "He won a bafta.");
    }

    #[test]
    fn a_heap_of_letters_that_is_shouted_is_no_initials() {
        assert_eq!(as_text("RUN AWAY NOW, ZORAKO!"), "Run away now, zorako!");
    }
}
