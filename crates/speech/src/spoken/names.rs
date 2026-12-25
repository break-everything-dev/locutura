//! What stands behind names: "Kaede-chan", "Henry VIII", and numbers written like that.

use super::{Near, Reading, Say, Taught, numbers, word};
use crate::sounds::ipa;

/// How Japanese people address each other. Without weight, as they hang on to the name.
const ADDRESSES: &[(&str, &str)] = &[
    ("chan", "tʃɑːn"),
    ("san", "sɑːn"),
    ("kun", "kuːn"),
    ("sama", "sɑːmə"),
    ("senpai", "ˈsɛnpaɪ"),
    ("sempai", "ˈsɛnpaɪ"),
    ("sensei", "ˈsɛnseɪ"),
    ("dono", "doʊnoʊ"),
    ("tan", "tɑːn"),
    ("nii", "niː"),
    ("niisan", "ˈniːsɑːn"),
    ("neesan", "ˈneɪsɑːn"),
    ("nee", "neɪ"),
    ("oniisan", "oʊˈniːsɑːn"),
    ("onii", "oʊˈniː"),
    ("onee", "oʊˈneɪ"),
    ("ojou", "ˈoʊdʒoʊ"),
];
/// What is counted with Roman numerals.
const COUNTED: [&str; 18] = [
    "chapter", "part", "act", "scene", "book", "volume", "episode", "phase", "stage", "route", "section",
    "world", "war", "class", "type", "level", "mark", "appendix",
];

pub(super) fn read(near: &Near, taught: &Taught) -> Option<Reading> {
    addressed(near.core(), taught).or_else(|| counted(near))
}

fn addressed(core: &str, taught: &Taught) -> Option<Reading> {
    let (core, is_owner) = core.strip_suffix("'s").map_or((core, false), |core| (core, true));
    let parts: Vec<&str> = core.split('-').collect();
    let address = |part: &str| {
        let plain = super::drawn_out::fluent(part).unwrap_or_else(|| part.to_owned()).to_lowercase();
        ADDRESSES.iter().find(|(written, _)| *written == plain).map(|(_, sounds)| *sounds)
    };
    if parts.len() < 2 || address(parts[parts.len() - 1]).is_none() {
        return None;
    }
    let mut says: Vec<Say> = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        match address(part) {
            Some(sounds) => {
                let mut sounds = ipa::known(sounds);
                if at > 0 && !(at == 1 && parts[0].len() < 2) {
                    crate::sounds::accent::weakened(&mut sounds, crate::sounds::Stress::Lesser);
                }
                says.push(Say::sounding(*part, sounds));
            }
            None => says.extend(word(part, taught)),
        }
    }
    if let Some(last) = says.last_mut().filter(|_| is_owner) {
        last.text.push_str("'s");
        last.sounds = last.sounds.take().map(crate::sounds::parts::owning);
    }
    Some(Reading::of(says))
}

/// "Chapter IV" is the fourth in a row, "Louis XIV" the fourteenth of his name.
fn counted(near: &Near) -> Option<Reading> {
    let (core, before) = (near.core(), near.before());
    let number = roman(core)?;
    if COUNTED.contains(&before.to_lowercase().as_str()) {
        return Some(Reading::text(&numbers::cardinal(number)));
    }
    let is_name = before.len() > 2 && before.starts_with(char::is_uppercase) && !near.all_capitals;
    // One letter is an initial or "I": "Henry V" cannot be told from "Vitamin C".
    (is_name && core.len() > 1).then(|| Reading::text(&format!("the {}", numbers::ordinal(number))))
}

fn roman(core: &str) -> Option<u64> {
    let values: Option<Vec<u64>> = core
        .chars()
        .map(|letter| match letter {
            'I' => Some(1),
            'V' => Some(5),
            'X' => Some(10),
            'L' => Some(50),
            _ => None,
        })
        .collect();
    let values = values.filter(|values| !values.is_empty())?;
    // A smaller one before a larger one is taken away: "IX".
    let is_taken_away = |at: usize| values.get(at + 1).is_some_and(|next| *next > values[at]);
    let (away, kept): (Vec<usize>, Vec<usize>) = (0..values.len()).partition(|&at| is_taken_away(at));
    let sum = |places: Vec<usize>| places.into_iter().map(|at| values[at]).sum::<u64>();
    sum(kept).checked_sub(sum(away)).filter(|&number| number > 0 && in_roman(number) == core)
}

/// Only what is written properly counts: "IIX" and "VX" are something else.
fn in_roman(mut number: u64) -> String {
    let steps = [(50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut written = String::new();
    for (value, letters) in steps {
        while number >= value {
            written.push_str(letters);
            number -= value;
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::super::as_text;
    use super::*;

    #[test]
    fn roman_numerals_are_read_where_they_must_be_numbers() {
        assert_eq!(as_text("Chapter IV"), "Chapter four");
        assert_eq!(as_text("Louis XIV is dead."), "Louis the fourteenth is dead.");
        assert_eq!(as_text("Only I know."), "Only I know.");
        assert_eq!((roman("XLIX"), roman("IIX"), roman("MIX")), (Some(49), None, None));
    }

    #[test]
    fn the_address_stays_with_the_name() {
        assert_eq!(as_text("Kaede-chan!"), "Kaede chan!");
        assert_eq!(as_text("Onii-chaaan's bag"), "Onii chaaan's bag");
        assert!(addressed("well-known", &Taught::default()).is_none());
    }
}
