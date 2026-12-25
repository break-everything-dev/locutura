//! From the parts of a line to the signs that Chotu reads.

use std::{collections::HashMap, sync::LazyLock};

use crate::{
    sounds::{
        Stress, Word,
        accent::{Accent, accented, hurried, weakened},
        kokoro, sounds_of,
    },
    spoken::{Mark, Part, Say},
};

static VOCABULARY: &str = include_str!("../../../data/chotu/vocab.json");
/// Stands at the beginning and the end of every line.
const EDGE: i64 = 0;

/// A word on its way into the script.
struct Spoken {
    word: Word,
    /// Whether the sentence hurries over it.
    is_hurried: bool,
    /// The stress it has if the sentence does.
    weak: Stress,
    breaks_off: bool,
}

/// The numbers of the signs, ready for the network.
pub(super) fn numbers(script: &str) -> Vec<i64> {
    static KNOWN: LazyLock<HashMap<char, i64>> = LazyLock::new(|| {
        let signs: HashMap<String, i64> = serde_json::from_str(VOCABULARY).unwrap_or_default();
        signs.into_iter().filter_map(|(sign, number)| Some((sign.chars().next()?, number))).collect()
    });
    let signs = script.chars().filter_map(|sign| KNOWN.get(&sign).copied());
    [EDGE].into_iter().chain(signs).chain([EDGE]).collect()
}

/// The whole line in phonetic script. Empty if there is nothing to say.
pub(super) fn script(parts: &[Part], ends_sentence: bool, accent: Accent) -> String {
    let mut script = String::new();
    for clause in parts.split_inclusive(|part| matches!(part, Part::Mark(_))) {
        let words: Vec<Spoken> = clause
            .iter()
            .filter_map(|part| match part {
                Part::Word(say) => Some(spoken(say, accent)),
                Part::Mark(_) => None,
            })
            .filter(|spoken| !spoken.word.is_empty())
            .collect();
        let breaks_off: Vec<bool> = words.iter().map(|spoken| spoken.breaks_off).collect();
        let words = weighed(words);
        for (at, word) in words.iter().enumerate() {
            if !script.is_empty() {
                script.push(' ');
            }
            let next = words.get(at + 1).and_then(|next| next.first());
            kokoro::write(&accented(word, next, accent), accent, &mut script);
            // Without a pause "wə wə wʌt" runs together into a word of its own.
            script.push_str(if breaks_off[at] { "," } else { "" });
        }
        if let (Some(Part::Mark(mark)), false) = (clause.last(), script.is_empty()) {
            script.push_str(sign(*mark));
        }
    }
    if script.ends_with(char::is_alphabetic) {
        script.push(if ends_sentence { '.' } else { ',' });
    }
    script
}

fn spoken(say: &Say, accent: Accent) -> Spoken {
    if let Some(word) = &say.sounds {
        return Spoken {
            word: word.clone(),
            is_hurried: false,
            weak: Stress::Main,
            breaks_off: say.breaks_off,
        };
    }
    // Whoever shouts a small word means it.
    let is_shouted = say.text.len() > 1 && say.text.chars().all(char::is_uppercase);
    match hurried(&say.text.to_lowercase(), accent).filter(|_| !is_shouted) {
        Some((word, weak)) => Spoken { word, is_hurried: true, weak, breaks_off: false },
        None => {
            Spoken { word: sounds_of(&say.text).0, is_hurried: false, weak: Stress::Main, breaks_off: false }
        }
    }
}

/// Every clause has a word that carries it. If all of them are small ones, as in "Who are you?", it is the last
/// of those that weigh most.
fn weighed(words: Vec<Spoken>) -> Vec<Word> {
    let has_carrier = words.iter().any(|spoken| !spoken.is_hurried && !spoken.breaks_off);
    let small = (0..words.len()).filter(|&at| words[at].is_hurried);
    let carrier = small.max_by_key(|&at| (words[at].weak, at)).filter(|_| !has_carrier);
    let weigh = |(at, mut spoken): (usize, Spoken)| {
        if spoken.is_hurried && carrier != Some(at) {
            weakened(&mut spoken.word, spoken.weak);
        }
        spoken.word
    };
    words.into_iter().enumerate().map(weigh).collect()
}

const fn sign(mark: Mark) -> &'static str {
    match mark {
        Mark::Comma => ",",
        Mark::Stop => ".",
        Mark::Question => "?",
        Mark::Exclamation => "!",
        Mark::Astonishment => "?!",
        Mark::Trail => "…",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spoken::{Taught, spoken as parts};

    fn said(line: &str, accent: Accent) -> String {
        script(&parts(line, &Taught::default()), true, accent)
    }

    #[test]
    fn small_words_are_hurried_over() {
        assert_eq!(said("Wait, what are you doing here?", Accent::American), "wˈAt, wˌʌt ɑɹ ju dˌuɪŋ hˈɪɹ?");
        assert_eq!(said("Wait, what are you doing here?", Accent::British), "wˈAt, wˌɒt ɑː juː dˌuːɪŋ hˈɪə?");
    }

    #[test]
    fn every_clause_has_a_word_that_carries_it() {
        assert_eq!(said("What?", Accent::American), "wˈʌt?");
        assert_eq!(said("It is.", Accent::American), "ɪt ˈɪz.");
    }

    #[test]
    fn words_run_into_each_other() {
        assert_eq!(said("The end of an hour", Accent::British), "ði ˈɛnd ɒv ən ˈWə.");
        assert_eq!(said("for a while", Accent::British), "fəɹ ɐ wˈIl.");
    }

    #[test]
    fn whoever_gets_stuck_pauses_for_a_moment() {
        assert_eq!(said("W-w-what?!", Accent::American), "wə, wə, wˈʌt?!");
    }

    #[test]
    fn a_line_without_a_sign_gets_one() {
        let parts = parts("Come home", &Taught::default());
        assert!(script(&parts, false, Accent::American).ends_with(','));
        assert!(script(&parts, true, Accent::American).ends_with('.'));
        assert_eq!(script(&[], true, Accent::American), "");
    }

    #[test]
    fn all_signs_are_known_to_the_network() {
        for accent in [Accent::British, Accent::American] {
            let script =
                said("Measure the thin, young judge's chair; yes, fur! Oh, how royal… Hmph?!", accent);
            assert_eq!(numbers(&script).len(), script.chars().count() + 2, "{script}");
        }
        assert_eq!(numbers("wˈAt"), [0, 65, 156, 24, 62, 0]);
    }
}
