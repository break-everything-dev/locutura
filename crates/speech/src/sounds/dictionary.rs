//! What a pronunciation dictionary of 125,000 words says.
//!
//! The data is the CMU Pronouncing Dictionary. Each word is divided into groups of letters with the sounds
//! they stand for, which is what [`super::guess`] learns from. See `data/words/README.md`.

use std::{cmp::Ordering, collections::HashMap, io::Read, sync::LazyLock};

use flate2::read::GzDecoder;
use serde::Deserialize;

use super::{
    ipa::known,
    phone::{Phone, Sound, Stress, Word, stressed},
};

static PACKED: &[u8] = include_bytes!("../../data/words/english.gz");
static COMMON: &str = include_str!("../../data/words/common.txt");
static CORRECTIONS: &str = include_str!("../../data/words/corrections.txt");

/// A few letters and the sounds they stand for, in the notation of the dictionary: "ph" and "F".
#[derive(Debug, Default)]
pub(super) struct Group {
    pub(super) letters: String,
    pub(super) signs: Vec<String>,
}

/// The dictionary itself. It is unpacked when it is first asked.
pub(super) struct Dictionary {
    /// By number. The first one is the end of a word.
    pub(super) groups: Vec<Group>,
    /// All words one after the other in alphabetical order, as numbers of groups.
    pub(super) numbers: Vec<u16>,
    /// Where each word begins.
    starts: Vec<u32>,
    /// Those whose letters say nothing about their sounds.
    odd: HashMap<String, Word>,
}

#[derive(Deserialize)]
struct Header {
    groups: Vec<(String, String)>,
    odd: Vec<(String, String)>,
}

pub(super) fn dictionary() -> &'static Dictionary {
    static UNPACKED: LazyLock<Dictionary> = LazyLock::new(Dictionary::unpack);
    &UNPACKED
}

/// How a word is said, if the dictionary has it. In small letters.
pub(crate) fn look_up(word: &str) -> Option<Word> {
    static CORRECTED: LazyLock<HashMap<&str, Word>> = LazyLock::new(|| {
        let lines = CORRECTIONS.lines().filter(|line| !line.starts_with('#'));
        lines.filter_map(|line| line.split_once(' ')).map(|(word, ipa)| (word, known(ipa))).collect()
    });
    CORRECTED.get(word).cloned().or_else(|| dictionary().find(word))
}

/// Whether ordinary books are full of the word. The dictionary itself also holds 50,000 surnames.
pub(crate) fn is_common(word: &str) -> bool {
    static WORDS: LazyLock<Vec<&str>> = LazyLock::new(|| COMMON.lines().collect());
    WORDS.binary_search(&word).is_ok()
}

impl Dictionary {
    #[expect(clippy::expect_used, reason = "the data is part of the program, and a test unpacks it")]
    fn unpack() -> Self {
        let mut data = Vec::new();
        GzDecoder::new(PACKED).read_to_end(&mut data).expect("a whole archive");
        let (size, rest) = data.split_first_chunk().expect("a size");
        let (header, numbers) = rest.split_at(u32::from_le_bytes(*size) as usize);
        let header: Header = serde_json::from_slice(header).expect("a header");
        let mut groups = vec![Group::default()];
        let signs = |signs: &str| signs.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        groups.extend(
            header.groups.into_iter().map(|(letters, sounds)| Group { letters, signs: signs(&sounds) }),
        );
        let mut odd = HashMap::new();
        for (word, sounds) in header.odd {
            let group = Group { letters: "a".to_owned(), signs: signs(&sounds) };
            odd.entry(word).or_insert_with(|| sounds_of(&[&group]));
        }
        let numbers: Vec<u16> =
            numbers.as_chunks::<2>().0.iter().map(|&bytes| u16::from_le_bytes(bytes)).collect();
        let mut starts = vec![0];
        starts.extend((1..numbers.len()).filter(|&at| numbers[at - 1] == 0).map(|at| at as u32));
        Self { groups, numbers, starts, odd }
    }

    fn find(&self, word: &str) -> Option<Word> {
        // The first of several readings, which stand one after the other.
        let place = self.starts.partition_point(|&start| self.compare(start, word) == Ordering::Less);
        let start = *self.starts.get(place)?;
        if self.compare(start, word) == Ordering::Equal {
            return Some(sounds_of(&self.entry(start).collect::<Vec<_>>()));
        }
        self.odd.get(word).cloned()
    }

    fn entry(&self, start: u32) -> impl Iterator<Item = &Group> {
        let numbers = &self.numbers[start as usize..];
        numbers.iter().take_while(|&&number| number != 0).map(|&number| &self.groups[usize::from(number)])
    }

    fn compare(&self, start: u32, word: &str) -> Ordering {
        self.entry(start).flat_map(|group| group.letters.bytes()).cmp(word.bytes())
    }
}

/// From the notation of the American dictionary to one that all accents can be read from. It writes 'sorry'
/// and 'palm' with one vowel, as Americans say them; the letters tell which one a British reader would use.
pub(super) fn sounds_of(groups: &[&Group]) -> Word {
    let signs: Vec<(&str, &str)> = groups
        .iter()
        .flat_map(|group| group.signs.iter().map(|sign| (group.letters.as_str(), sign.as_str())))
        .collect();
    let sign_at = |at: usize| signs.get(at).map_or("", |(_, sign)| sign);
    let mut word = Word::new();
    for (at, &(letters, sign)) in signs.iter().enumerate() {
        let (base, stress) = taken_apart(sign);
        let following = sign_at(at + 1);
        if base == "HH" && following == "W" {
            continue; // 'Whitby': the h of 'wh' is Scottish and Southern.
        }
        if base == "ER" {
            let vowel = if stress == Stress::None { "ə" } else { "ɜː" };
            word.extend([Phone::new(vowel, stress), Phone::plain("r")]);
            continue;
        }
        let after_tongue = word.last().is_some_and(|last| ["t", "d", "n"].contains(&last.sound));
        if base == "UW" && letters.starts_with(['u', 'e']) && after_tongue {
            word.push(Phone::plain("j"));
        }
        let before_r = following == "R";
        let context = Context {
            letters,
            next_letters: signs.get(at + 1).map_or("", |(letters, _)| letters),
            before_r,
            open_r: before_r && sign_at(at + 2).ends_with(|sign: char| sign.is_ascii_digit()),
        };
        word.push(Phone::new(sound(base, stress, &context), stress));
    }
    stressed(word)
}

struct Context<'a> {
    letters: &'a str,
    next_letters: &'a str,
    before_r: bool,
    /// Whether that r begins the next syllable.
    open_r: bool,
}

fn taken_apart(sign: &str) -> (&str, Stress) {
    match sign.as_bytes().last() {
        Some(b'0') => (&sign[..sign.len() - 1], Stress::None),
        Some(b'1') => (&sign[..sign.len() - 1], Stress::Main),
        Some(b'2') => (&sign[..sign.len() - 1], Stress::Lesser),
        _ => (sign, Stress::None),
    }
}

fn sound(base: &str, stress: Stress, near: &Context) -> Sound {
    let is_weak = stress == Stress::None;
    match base {
        "AH" if is_weak => "ə",
        "IY" if near.before_r && !near.open_r => "ɪə",
        "IY" if is_weak => "i",
        "AA" if near.letters == "o" => "ɒ",
        "AO" if near.letters == "o" && !near.before_r => "ɒ",
        "EH" if near.open_r && near.letters == "a" && near.next_letters == "rr" => "æ",
        "EH" if near.before_r && !(near.open_r && near.letters == "e") => "ɛə",
        "IH" if near.before_r && !(near.open_r && ["i", "y"].contains(&near.letters)) => "ɪə",
        "UH" if near.before_r => "ʊə",
        "AA" => "ɑː",
        "AE" => "æ",
        "AH" => "ʌ",
        "AO" => "ɔː",
        "AW" => "aʊ",
        "AY" => "aɪ",
        "B" => "b",
        "CH" => "tʃ",
        "D" => "d",
        "DH" => "ð",
        "EH" => "ɛ",
        "EY" => "eɪ",
        "F" => "f",
        "G" => "ɡ",
        "HH" => "h",
        "IH" => "ɪ",
        "IY" => "iː",
        "JH" => "dʒ",
        "K" => "k",
        "L" => "l",
        "M" => "m",
        "N" => "n",
        "NG" => "ŋ",
        "OW" => "oʊ",
        "OY" => "ɔɪ",
        "P" => "p",
        "R" => "r",
        "S" => "s",
        "SH" => "ʃ",
        "T" => "t",
        "TH" => "θ",
        "UH" => "ʊ",
        "UW" => "uː",
        "V" => "v",
        "W" => "w",
        "Y" => "j",
        "Z" => "z",
        // Only "ZH" is left.
        _ => "ʒ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    fn said(word: &str) -> String {
        written(&look_up(word).unwrap())
    }

    #[test]
    fn ordinary_words_are_known() {
        assert_eq!(said("wait"), "wˈeɪt");
        assert_eq!(said("a"), "ˈə", "the first word");
        assert_eq!(said("zywicki"), "zɪwˈɪki", "the last one");
        assert_eq!(look_up("quorvath"), None);
    }

    #[test]
    fn a_british_reader_can_tell_lot_from_palm() {
        assert_eq!(said("lost"), "lˈɒst");
        assert_eq!(said("father"), "fˈɑːðər");
        assert_eq!(said("tune"), "tjˈuːn");
        assert_eq!(said("here"), "hˈɪər");
    }

    #[test]
    fn what_the_dictionary_has_wrong_is_corrected() {
        assert_eq!(said("minute"), "mˈɪnɪt");
        assert_eq!(said("hermione"), "hərmˈaɪəni");
    }

    #[test]
    fn surnames_are_not_common_words() {
        assert!(is_common("wait") && is_common("zeal"));
        assert!(look_up("aaberg").is_some() && !is_common("aaberg"));
    }
}
