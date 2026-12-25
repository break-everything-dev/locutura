//! People who get stuck: "W-w-what?", "I-it's not that!", "N… no."

use super::{Near, Reading, Say, Taught, words};
use crate::sounds::{Phone, Stress, sounds_of};

/// Said with the beginnings of the word, never with the names of the letters.
pub(super) fn read(near: &Near, taught: &Taught) -> Option<Reading> {
    let core = near.core();
    if let Some((tries, word)) = core.rsplit_once('-') {
        let tries: Vec<&str> = tries.split('-').collect();
        // 'S-shaped' and 'D-day' are meant as letters, and 'co-conspirator' is a word.
        let is_stuck = !NOT_STUCK.contains(&word.to_lowercase().as_str())
            && tries.iter().all(|tried| tried.len() <= 3 && begins(tried, word));
        if is_stuck {
            // Twice is enough to be understood. "W-w-w-w-what" would take two seconds.
            let tries = tries.iter().take(2).map(|_| Say { breaks_off: true, ..attempt(word) });
            return Some(Reading::of(tries.chain(words(word, taught))));
        }
        return None;
    }
    // "N… no": the letter stands alone, and the next word begins with it.
    let is_letter = core.chars().count() == 1 && !core.eq_ignore_ascii_case("a");
    let goes_on = near.chunks[near.at].mark.is_some() && near.next().chars().count() > 1;
    (is_letter && goes_on && begins(core, near.next().split('-').next()?))
        .then(|| Reading::of([attempt(near.next())]))
}

const NOT_STUCK: [&str; 7] = ["day", "shaped", "shirt", "ray", "rays", "bend", "hop"];

fn begins(tried: &str, word: &str) -> bool {
    let (tried, word) = (tried.to_lowercase(), word.to_lowercase());
    !tried.is_empty()
        && tried.chars().all(char::is_alphabetic)
        && word.chars().count() > 1
        && (word.starts_with(&tried) || tried == "i" && word.starts_with('i'))
}

/// How somebody sounds who gets no further than the beginning of the word.
///
/// A voice that is given sounds says the first of them and a neutral vowel. A voice that reads would take a letter by its
/// name, "double-u what", so it is given a short word whole and of a long one the first syllable: "What, what?" and
/// "For, forgive me!" sound like somebody who is stuck.
fn attempt(word: &str) -> Say {
    let is_vowel = |letter: char| "aeiouyAEIOUY".contains(letter);
    let stem = word.split('\'').next().unwrap_or(word);
    let first = stem.find(is_vowel).unwrap_or(0);
    let row = stem[first..].find(|letter| !is_vowel(letter)).map(|length| first + length);
    let is_long = row.is_some_and(|end| stem[end..].trim_end_matches('e').contains(is_vowel));
    let after = row.and_then(|end| Some(end + stem[end..].chars().next()?.len_utf8()));
    let written = if is_long { &stem[..after.unwrap_or(stem.len())] } else { stem };
    let sounds = sounds_of(word).0;
    let vowel = sounds.iter().position(|phone| phone.is_vowel()).unwrap_or(sounds.len());
    if vowel == 0 {
        let first = Phone::new(sounds.first().map_or("ə", |phone| phone.sound), Stress::Main);
        return Say::sounding(written, vec![first]);
    }
    // Of 'str' only the s.
    let first = Phone::plain(sounds[0].sound);
    Say::sounding(written, vec![first, Phone::plain("ə")])
}

#[cfg(test)]
mod tests {
    use super::super::{Part, spoken};
    use super::*;
    use crate::sounds::ipa::written;

    fn sounds(line: &str) -> Vec<String> {
        let words = spoken(line, &Taught::default()).into_iter().filter_map(|part| match part {
            Part::Word(say) => Some(say.sounds.map_or(say.text, |word| written(&word))),
            Part::Mark(_) => None,
        });
        words.collect()
    }

    #[test]
    fn the_beginnings_are_said_as_sounds() {
        assert_eq!(sounds("W-w-what?!"), ["wə", "wə", "what"]);
        assert_eq!(sounds("I-it's not that!"), ["ˈɪ", "it's", "not", "that"]);
        assert_eq!(sounds("Th-that's mine."), ["ðə", "that's", "mine"]);
        assert_eq!(sounds("N... no."), ["nə", "no"]);
        assert_eq!(sounds("Sh-she knew"), ["ʃə", "she", "knew"]);
    }

    #[test]
    fn a_voice_that_reads_is_given_no_single_letters() {
        for (written, said) in [
            ("W-what?!", "what, what?!"),
            ("Th-that's mine!", "that, that's mine!"),
            ("F-forgive me!", "for, forgive me!"),
            ("N… no!", "no... no!"),
        ] {
            assert_eq!(super::super::as_text(written), said);
        }
    }

    #[test]
    fn letters_that_are_meant_are_left_alone() {
        for line in ["T-shirt", "X-ray", "Plan B... works"] {
            assert!(!sounds(line).iter().any(|word| word.ends_with('ə')), "{line}: {:?}", sounds(line));
        }
    }
}
