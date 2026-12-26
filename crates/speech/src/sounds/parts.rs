//! Words that no dictionary lists because everybody can make them: "he'll", 'unhappily', 'moonlit'.

use super::{
    dictionary::{is_common, look_up},
    phone::{Phone, Sound, Stress, Word},
};

const HISSES: [Sound; 6] = ["s", "z", "ʃ", "ʒ", "tʃ", "dʒ"];
const VOICELESS: [Sound; 5] = ["p", "t", "k", "f", "θ"];

/// A word with something behind an apostrophe.
pub(crate) fn contracted(word: &str) -> Option<Word> {
    let word = word.trim_start_matches('\'');
    let irregular: &[Sound] = match word {
        "don't" => &["d", "oʊ", "n", "t"],
        "won't" => &["w", "oʊ", "n", "t"],
        "can't" => &["k", "æ", "n", "t"],
        "ain't" => &["eɪ", "n", "t"],
        "aren't" => &["ɑː", "r", "n", "t"],
        "y'all" => &["j", "ɔː", "l"],
        _ => &[],
    };
    if !irregular.is_empty() {
        return Some(super::phone::stressed(irregular.iter().map(|sound| Phone::plain(sound)).collect()));
    }
    let (stem, ending) = word.rsplit_once('\'')?;
    if stem.is_empty() {
        return Some(super::sounds_of(ending).0).filter(|word| !word.is_empty());
    }
    // 'doin'' is 'doing' without its g, and 'the boys'' sounds like 'the boys'.
    if ending.is_empty() {
        return Some(super::sounds_of(stem).0);
    }
    if let (Some(stem), "t") = (stem.strip_suffix('n'), ending) {
        return Some(with(super::sounds_of(stem).0, &["ə", "n", "t"]));
    }
    let word = super::sounds_of(stem).0;
    let last = word.last()?.sound;
    let tail: &[Sound] = match ending {
        "s" => plural(last),
        "ll" => &["ə", "l"],
        "re" => &["ə", "r"],
        "ve" => &["ə", "v"],
        "d" if ["t", "d"].contains(&last) => &["ɪ", "d"],
        "d" => &["d"],
        "m" => &["m"],
        _ => {
            return Some(with(word, &super::sounds_of(ending).0.iter().map(|p| p.sound).collect::<Vec<_>>()));
        }
    };
    Some(with(word, tail))
}

/// A known word with an ending or a beginning, or two known words in one.
pub(crate) fn derived(word: &str) -> Option<Word> {
    let ordinary = |stem: &str| (stem.len() > 2 && is_common(stem)).then(|| look_up(stem)).flatten();
    // 'hoped' is made of 'hope', 'stopped' of 'stop', 'tried' of 'try'.
    let stem_of = |ending: &str| {
        // "Sss" is a hiss and no word with three endings.
        let stem = word.strip_suffix(ending).filter(|stem| !stem.is_empty())?;
        let doubled = stem.len() > 3 && stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2];
        ordinary(stem)
            .or_else(|| ordinary(&format!("{stem}e")).filter(|_| ending.starts_with(['e', 'i'])))
            .or_else(|| ordinary(&stem[..stem.len() - 1]).filter(|_| doubled))
            .or_else(|| ordinary(&format!("{}y", stem.strip_suffix('i')?)))
    };
    let ended = |ending: &str| {
        let stem = stem_of(ending)?;
        let last = stem.last()?.sound;
        let tail: &[Sound] = match ending {
            "s" | "es" => plural(last),
            "ed" if ["t", "d"].contains(&last) => &["ɪ", "d"],
            "ed" if VOICELESS.contains(&last) || ["s", "ʃ", "tʃ"].contains(&last) => &["t"],
            "ed" => &["d"],
            "ing" => &["ɪ", "ŋ"],
            "ly" => &["l", "i"],
            "ness" => &["n", "ə", "s"],
            "less" => &["l", "ə", "s"],
            "ful" => &["f", "ə", "l"],
            "ish" => &["ɪ", "ʃ"],
            "er" => &["ə", "r"],
            "est" => &["ɪ", "s", "t"],
            "like" => &["l", "aɪ", "k"],
            _ => &["i"],
        };
        Some(with(stem, tail))
    };
    let endings = ["ness", "less", "like", "ing", "ful", "ish", "est", "ed", "es", "ly", "er", "s", "y"];
    if let Some(found) = endings.into_iter().find_map(ended) {
        return Some(found);
    }
    let beginnings: [(&str, &[Sound]); 5] = [
        ("un", &["ʌ", "n"]),
        ("re", &["r", "iː"]),
        ("mis", &["m", "ɪ", "s"]),
        ("over", &["oʊ", "v", "ə", "r"]),
        ("out", &["aʊ", "t"]),
    ];
    let begun = |(written, sounds): (&str, &[Sound])| {
        let rest = word.strip_prefix(written)?;
        let rest = ordinary(rest).or_else(|| derived(rest))?;
        let mut whole: Word = sounds.iter().map(|sound| Phone::plain(sound)).collect();
        if let Some(vowel) = whole.iter_mut().find(|phone| phone.is_vowel()) {
            vowel.stress = Stress::Lesser;
        }
        whole.extend(rest);
        Some(whole)
    };
    beginnings.into_iter().find_map(begun).or_else(|| {
        (3..=word.len().saturating_sub(3)).filter(|&cut| word.is_char_boundary(cut)).find_map(|cut| {
            let (mut first, second) = (ordinary(&word[..cut])?, ordinary(&word[cut..])?);
            first.extend(second.into_iter().map(lessened));
            Some(first)
        })
    })
}

/// The word with the ending of "Mira's" and "NPCs".
pub(crate) fn owning(word: Word) -> Word {
    let tail = word.last().map_or(&[] as &[Sound], |last| plural(last.sound));
    with(word, tail)
}

/// How a plural or a possessive ends after this sound.
fn plural(last: Sound) -> &'static [Sound] {
    if HISSES.contains(&last) {
        &["ɪ", "z"]
    } else if VOICELESS.contains(&last) {
        &["s"]
    } else {
        &["z"]
    }
}

fn with(mut word: Word, tail: &[Sound]) -> Word {
    word.extend(tail.iter().map(|sound| Phone::plain(sound)));
    word
}

const fn lessened(phone: Phone) -> Phone {
    match phone.stress {
        Stress::Main => Phone::new(phone.sound, Stress::Lesser),
        _ => phone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    #[test]
    fn contractions_are_said_like_their_parts() {
        for (word, expected) in [
            ("don't", "dˈoʊnt"),
            ("isn't", "ˈɪzənt"),
            ("mother's", "mˈʌðərz"),
            ("cat's", "kˈæts"),
            ("he'd", "hˈiːd"),
        ] {
            assert_eq!(contracted(word).map(|word| written(&word)).as_deref(), Some(expected), "{word}");
        }
        assert_eq!(contracted("house"), None);
    }

    #[test]
    fn words_that_everybody_can_make_are_made() {
        for (word, expected) in
            [("candlelike", "kˈændəllaɪk"), ("moonfire", "mˈuːnfˌaɪər"), ("unremembered", "ˌʌnrɪmˈɛmbərd")]
        {
            assert_eq!(derived(word).map(|word| written(&word)).as_deref(), Some(expected), "{word}");
        }
        assert_eq!(derived("quorvath"), None);
    }
}
