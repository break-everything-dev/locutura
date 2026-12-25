//! Japanese names in Latin letters, which visual novels are full of.
//!
//! An English reader who has never met a Kaede says 'kayd'. Japanese spelling is so regular that a word
//! either follows it from the first letter to the last or is not Japanese. The sounds are those that English
//! has, because the name stands in an English sentence.

use super::phone::{Phone, Sound, Stress, Word};

/// What can stand before a vowel, and the vowels that follow it. Longer ones first.
const ONSETS: &[(&str, &[Sound], &str)] = &[
    ("ky", &["k", "j"], "auo"),
    ("gy", &["ɡ", "j"], "auo"),
    ("ny", &["n", "j"], "auo"),
    ("hy", &["h", "j"], "auo"),
    ("my", &["m", "j"], "auo"),
    ("ry", &["r", "j"], "auo"),
    ("by", &["b", "j"], "auo"),
    ("py", &["p", "j"], "auo"),
    ("sh", &["ʃ"], "aiueo"),
    ("ch", &["tʃ"], "aiueo"),
    ("ts", &["t", "s"], "u"),
    ("k", &["k"], "aiueo"),
    ("g", &["ɡ"], "aiueo"),
    ("s", &["s"], "aueo"),
    ("z", &["z"], "aueo"),
    ("j", &["dʒ"], "aiueo"),
    ("t", &["t"], "aeo"),
    ("d", &["d"], "aeo"),
    ("n", &["n"], "aiueo"),
    ("h", &["h"], "aieo"),
    ("f", &["f"], "u"),
    ("b", &["b"], "aiueo"),
    ("p", &["p"], "aiueo"),
    ("m", &["m"], "aiueo"),
    ("y", &["j"], "auo"),
    ("r", &["r"], "aiueo"),
    ("w", &["w"], "ao"),
    ("", &[], "aiueo"),
];

/// One beat: consonants, a vowel, and perhaps an n that closes it.
struct Beat {
    onset: &'static [Sound],
    vowel: Sound,
    is_long: bool,
    closes: bool,
}

/// How a name is said that is spelt like a Japanese one. In small letters.
pub(crate) fn read(name: &str) -> Option<Word> {
    let beats = beats(name)?;
    if beats.len() < 2 {
        return None;
    }
    // Where English speakers put the weight: on a long syllable near the end, or else on the last but one.
    let last = beats.len() - 1;
    let heavy = |at: &usize| beats[*at].is_long || beats[*at].closes;
    let main = (last.saturating_sub(2)..last).rev().find(heavy).unwrap_or(last - 1);
    let mut word = Word::new();
    for (at, beat) in beats.iter().enumerate() {
        word.extend(beat.onset.iter().map(|sound| Phone::plain(sound)));
        let vowel = match beat.vowel {
            "ɑː" if at == last && !beat.closes => "ə",
            "iː" if at == last => "i",
            "ɛ" if at == last && !beat.closes => "eɪ",
            other => other,
        };
        word.push(Phone::new(vowel, if at == main { Stress::Main } else { Stress::None }));
        if beat.closes {
            word.push(Phone::plain("n"));
        }
    }
    Some(word)
}

fn beats(name: &str) -> Option<Vec<Beat>> {
    let mut beats: Vec<Beat> = Vec::new();
    let mut rest = name;
    while !rest.is_empty() {
        if let Some(after) = closing_n(rest) {
            let beat = beats.last_mut().filter(|beat| !beat.closes)?;
            beat.closes = true;
            rest = after;
            continue;
        }
        rest = without_doubling(rest);
        let (letters, onset, _) = ONSETS.iter().find(|(letters, _, vowels)| {
            rest.strip_prefix(letters).is_some_and(|after| after.starts_with(|next| vowels.contains(next)))
        })?;
        rest = &rest[letters.len()..];
        // 'Daisuke' is said 'dice-kay'.
        if *letters == "s" && rest.starts_with("uke") && !beats.is_empty() {
            rest = &rest[2..];
            beats.push(Beat { onset: &["s", "k"], vowel: "ɛ", is_long: false, closes: false });
            rest = &rest[1..];
            continue;
        }
        let (length, vowel, is_long) = vowel_at(rest)?;
        rest = &rest[length..];
        beats.push(Beat { onset, vowel, is_long, closes: false });
    }
    Some(beats)
}

/// An n before a consonant or at the end belongs to the beat before it. An apostrophe says so before a vowel.
fn closing_n(rest: &str) -> Option<&str> {
    let after = rest.strip_prefix('n')?;
    match after.chars().next() {
        Some('\'') => Some(&after[1..]),
        Some('a' | 'i' | 'u' | 'e' | 'o' | 'y') => None,
        _ => Some(after),
    }
}

/// 'Hokkaidou', 'Bocchi': English has no long consonants.
fn without_doubling(rest: &str) -> &str {
    let mut letters = rest.chars();
    match (letters.next(), letters.next()) {
        (Some(first), Some(second)) if first == second && "kstpgdbzj".contains(first) => &rest[1..],
        (Some('t' | 'c'), Some('c')) => &rest[1..],
        _ => rest,
    }
}

fn vowel_at(rest: &str) -> Option<(usize, Sound, bool)> {
    let pairs = [
        ("ou", "oʊ"),
        ("oo", "oʊ"),
        ("oh", "oʊ"),
        ("uu", "uː"),
        ("ei", "eɪ"),
        ("ee", "eɪ"),
        ("aa", "ɑː"),
        ("ii", "iː"),
        ("ai", "aɪ"),
    ];
    // The h of 'Itoh' makes the vowel long, that of 'Yohane' begins a beat.
    let is_pair = |pair: &str| {
        rest.starts_with(pair)
            && !(pair.ends_with('h') && rest[2..].starts_with(['a', 'i', 'u', 'e', 'o', 'y']))
    };
    if let Some((pair, sound)) = pairs.into_iter().find(|(pair, _)| is_pair(pair)) {
        return Some((pair.len(), sound, true));
    }
    let sound = match rest.chars().next()? {
        'a' => "ɑː",
        'i' => "iː",
        'u' => "uː",
        'e' => "ɛ",
        'o' => "oʊ",
        _ => return None,
    };
    Some((1, sound, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    #[test]
    fn japanese_names_are_read_as_they_are_spelt() {
        for (name, expected) in [
            ("kaede", "kɑːˈɛdeɪ"),
            ("haruto", "hɑːrˈuːtoʊ"),
            ("ryouta", "rjˈoʊtə"),
            ("shun'ichi", "ʃˈuːniːtʃi"),
            ("daisuke", "dˈaɪskeɪ"),
            ("bocchi", "bˈoʊtʃi"),
            ("tsubasa", "tsuːbˈɑːsə"),
            ("kenji", "kˈɛndʒi"),
        ] {
            assert_eq!(read(name).map(|word| written(&word)).as_deref(), Some(expected), "{name}");
        }
    }

    #[test]
    fn one_letter_that_does_not_fit_is_enough_to_leave_it_to_others() {
        for name in ["melindra", "quorvath", "vera", "tilo", "strange", "ka", "", "é"] {
            assert_eq!(read(name), None, "{name}");
        }
    }
}
