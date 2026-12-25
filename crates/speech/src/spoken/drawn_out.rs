//! Words that somebody stretches: "Nooooo", "Heeey", "Pleeease".

use super::{Near, Reading, Say, Taught};
use crate::sounds::{dictionary::is_common, sounds_of};

pub(super) fn read(near: &Near, taught: &Taught) -> Option<Reading> {
    let core = near.core();
    let says = core.split('-').map(|part| match fluent(part) {
        Some(plain) => taught.say(&plain).unwrap_or_else(|| {
            let sounds = sounds_of(&plain).0;
            Say::sounding(plain, sounds)
        }),
        None => taught.say(part).unwrap_or_else(|| Say::sounding(part, sounds_of(part).0)),
    });
    core.split('-').any(|part| fluent(part).is_some()).then(|| Reading::of(says))
}

/// The word without the stretching, or nothing if it is not stretched.
pub(super) fn fluent(word: &str) -> Option<String> {
    let letters: Vec<char> = word.chars().collect();
    if !letters.iter().all(|letter| letter.is_alphabetic() || *letter == '\'') {
        return None;
    }
    let same = |a: &char, b: &char| a.to_lowercase().eq(b.to_lowercase());
    let longest = letters.chunk_by(same).map(<[char]>::len).max()?;
    let kept = |most: usize| -> String {
        letters.chunk_by(same).flat_map(|row| row.iter().take(if row.len() > 1 { most } else { 1 })).collect()
    };
    let (one, two) = (kept(1), kept(2));
    match longest {
        // 'Heyy', but not 'been' or 'Aaron'.
        2 => {
            let ends_doubled =
                letters.len() > 2 && same(&letters[letters.len() - 1], &letters[letters.len() - 2]);
            let lowered = word.to_lowercase();
            (ends_doubled && !is_common(&lowered) && is_common(&one.to_lowercase())).then_some(one)
        }
        0 | 1 => None,
        // 'Sooo' is 'so', and 'sleeeep' is 'sleep'.
        _ if is_common(&two.to_lowercase()) && !is_common(&one.to_lowercase()) => Some(two),
        _ => Some(one),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretched_words_are_found() {
        for (stretched, plain) in [
            ("Nooooo", "No"),
            ("Heeey", "Hey"),
            ("sleeeep", "sleep"),
            ("Pleeease", "Please"),
            ("Whaaaat", "What"),
            ("Heyy", "Hey"),
            ("Harutooo", "Haruto"),
        ] {
            assert_eq!(fluent(stretched).as_deref(), Some(plain));
        }
    }

    #[test]
    fn double_letters_are_no_stretching() {
        for word in ["been", "Aaron", "off", "see", "bookkeeper", "I", "Hmm"] {
            assert_eq!(fluent(word), None, "{word}");
        }
    }
}
