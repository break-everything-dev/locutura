//! One notation for the sounds of all accents of English, the one that dictionaries for everybody use:
//! `/hərˈmaɪəni/` keeps its r, and a British voice drops it later.

/// The sign of a sound in the International Phonetic Alphabet, always one of [`VOWELS`] or [`CONSONANTS`].
pub(crate) type Sound = &'static str;

pub(crate) const VOWELS: [Sound; 24] = [
    "iː", "ɪ", "i", "ɛ", "æ", "ɑː", "ɒ", "ɔː", "ʌ", "ʊ", "uː", "u", "ɜː", "ə", "eɪ", "aɪ", "ɔɪ", "aʊ", "oʊ",
    "ɛə", "ɪə", "ʊə", "ɒ̃", "æ̃",
];
pub(crate) const CONSONANTS: [Sound; 25] = [
    "p", "b", "t", "d", "k", "ɡ", "m", "n", "ŋ", "f", "v", "θ", "ð", "s", "z", "ʃ", "ʒ", "h", "l", "r", "w",
    "j", "tʃ", "dʒ", "x",
];

/// How strongly a syllable is said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Stress {
    #[default]
    None,
    Lesser,
    Main,
}

/// One sound. A vowel carries the stress of its syllable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Phone {
    pub(crate) sound: Sound,
    pub(crate) stress: Stress,
}

/// The sounds of one word.
pub(crate) type Word = Vec<Phone>;

impl Phone {
    pub(crate) const fn new(sound: Sound, stress: Stress) -> Self {
        Self { sound, stress }
    }

    /// A consonant, or a vowel without stress.
    pub(crate) const fn plain(sound: Sound) -> Self {
        Self::new(sound, Stress::None)
    }

    pub(crate) fn is_vowel(self) -> bool {
        VOWELS.contains(&self.sound)
    }
}

/// Gives a word the one main stress that every word has, on its first full vowel if nobody said where.
pub(crate) fn stressed(mut word: Word) -> Word {
    if word.iter().any(|phone| phone.stress == Stress::Main) {
        return word;
    }
    let first = |good: fn(&Phone) -> bool| word.iter().position(|phone| phone.is_vowel() && good(phone));
    let place = first(|phone| phone.stress != Stress::None)
        .or_else(|| first(|phone| phone.sound != "ə"))
        .or_else(|| first(|_| true));
    if let Some(place) = place {
        word[place].stress = Stress::Main;
    }
    word
}
