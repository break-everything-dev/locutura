//! What an accent makes of the sounds, and what a sentence makes of its words.

use super::{
    ipa::known,
    phone::{Phone, Stress, Word},
};

/// How the voice was brought up. All others are read like one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accent {
    British,
    American,
}

/// Words that a sentence hurries over, with their sounds there. The dictionary has them as they are said
/// alone. Those of the second list keep a lesser stress.
const HURRIED: &str = "\
    a ə|an ən|the ðə|to tə|of ɒv|and ænd|for fər|from frɒm|by baɪ|with wɪð|at æt|as æz|in ɪn|is ɪz|are ɑːr|am æm|\
    was wɒz|were wɜːr|been biːn|be biː|have hæv|has hæz|had hæd|can kæn|could kʊd|will wɪl|would wʊd|should ʃʊd|\
    shall ʃæl|must mʌst|do duː|or ɔːr|if ɪf|than ðæn|that ðæt|this ðɪs|these ðiːz|i aɪ|you juː|he hiː|she ʃiː|we wiː|\
    they ðeɪ|it ɪt|my maɪ|your jɔːr|his hɪz|her hɜːr|its ɪts|our aʊər|their ðɛər|there ðɛər|i'm aɪm|i'd aɪd|i'll aɪl|\
    i've aɪv|you're jɔːr|you'll juːl|you've juːv|you'd juːd|he's hiːz|she's ʃiːz|it's ɪts|it'll ɪtəl|we're wɪər|\
    we've wiːv|we'll wiːl|we'd wiːd|they're ðɛər|they've ðeɪv|they'll ðeɪl|he'd hiːd|he'll hiːl|she'd ʃiːd|\
    she'll ʃiːl|there's ðɛərz|that's ðæts|let's lɛts|wasn't wɒzənt|weren't wɜːrnt";
const HALF_HURRIED: &str = "\
    on ɒn|me miː|him hɪm|us ʌs|them ðɛm|what wɒt|what's wɒts|when wɛn|where wɛər|where's wɛərz|why waɪ|how haʊ|\
    how's haʊz|which wɪtʃ|who huː|who's huːz|here's hɪərz|but bʌt|so soʊ|not nɒt|up ʌp|out aʊt|into ɪntuː|\
    might maɪt|may meɪ|just dʒʌst|then ðɛn|some sʌm|about əˈbaʊt|because bɪˈkɒz|going ˈɡoʊɪŋ|doing ˈduːɪŋ|\
    over ˈoʊvər|too tuː|very ˈvɛri|like laɪk";

/// A word that a sentence hurries over, with the most stress that it has there. In small letters.
pub(crate) fn hurried(word: &str, accent: Accent) -> Option<(Word, Stress)> {
    // Americans say these with another vowel, not only with another colour of the same.
    let american = match word {
        "was" => "wʌz",
        "wasn't" => "wʌzənt",
        "what" => "wʌt",
        "what's" => "wʌts",
        "of" => "ʌv",
        "from" => "frʌm",
        "because" => "bɪˈkʌz",
        _ => "",
    };
    let find = |table: &'static str| {
        table.split('|').filter_map(|entry| entry.split_once(' ')).find(|(written, _)| *written == word)
    };
    let (ipa, stress) = find(HURRIED)
        .map(|(_, ipa)| (ipa, Stress::None))
        .or_else(|| find(HALF_HURRIED).map(|(_, ipa)| (ipa, Stress::Lesser)))?;
    let ipa = if accent == Accent::American && !american.is_empty() { american } else { ipa };
    Some((known(ipa), stress))
}

/// Takes stress away until at most this much is left.
pub(crate) fn weakened(word: &mut [Phone], most: Stress) {
    for phone in word {
        phone.stress = if phone.stress == Stress::Main { most } else { Stress::None };
    }
}

/// Fits a word to the accent and to the word that follows it.
pub(crate) fn accented(word: &[Phone], next: Option<&Phone>, accent: Accent) -> Word {
    let before_vowel = next.is_some_and(|next| next.is_vowel());
    let mut said = Word::with_capacity(word.len() + 1);
    for (at, &phone) in word.iter().enumerate() {
        let following = word.get(at + 1);
        let before = said.last().map(|before| before.sound);
        // The r at the end of a word is said if the next one begins with a vowel: 'for a while'.
        let is_kept = following.map_or(before_vowel, |following| following.is_vowel());
        match (accent, phone.sound) {
            (Accent::British, "r") if !is_kept && said.last().is_some_and(|before| before.is_vowel()) => {
                // 'hour', 'fire': what is left of the r is a neutral vowel.
                if matches!(before, Some("aʊ" | "aɪ" | "ɔɪ" | "eɪ" | "oʊ" | "iː" | "uː")) {
                    said.push(Phone::plain("ə"));
                }
            }
            (Accent::American, "j")
                if matches!(before, Some("t" | "d" | "n" | "s" | "z" | "θ" | "l"))
                    && following.is_some_and(|following| following.sound.starts_with('u')) => {}
            _ => said.push(phone),
        }
    }
    // 'the' before a vowel.
    if before_vowel && said.len() == 2 && said[0].sound == "ð" && said[1].sound == "ə" {
        said[1].sound = "i";
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    fn said(ipa: &str, next: Option<&str>, accent: Accent) -> String {
        let next = next.map(|next| known(next)[0]);
        written(&accented(&known(ipa), next.as_ref(), accent))
    }

    #[test]
    fn british_voices_say_an_r_only_before_a_vowel() {
        assert_eq!(said("ˈmɑːrnər", None, Accent::British), "mˈɑːnə");
        assert_eq!(said("ˈmɑːrnər", None, Accent::American), "mˈɑːrnər");
        assert_eq!(said("fər", Some("ə"), Accent::British), "fˈər");
        assert_eq!(said("ˈaʊr", None, Accent::British), "ˈaʊə");
        assert_eq!(said("ˈvɛri", None, Accent::British), "vˈɛri");
    }

    #[test]
    fn americans_leave_out_the_j_of_tune() {
        assert_eq!(said("tjuːn", None, Accent::American), "tˈuːn");
        assert_eq!(said("fjuː", None, Accent::American), "fjˈuː");
    }

    #[test]
    fn a_sentence_hurries_over_its_small_words() {
        let (word, stress) = hurried("of", Accent::American).unwrap();
        assert_eq!((written(&word).as_str(), stress), ("ˈʌv", Stress::None));
        assert_eq!(hurried("lantern", Accent::British), None);
    }
}
