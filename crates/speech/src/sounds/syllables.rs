//! Where one syllable ends and the next begins, and whether a mouth can say it at all.

use super::phone::{Phone, Sound, Stress};

/// What English readers say at the beginning of a syllable, common borrowings included.
const ONSETS: &str = "\
    p+l p+r p+j b+l b+r b+j t+r t+w t+j d+r d+w d+j k+l k+r k+w k+j ɡ+l ɡ+r ɡ+w ɡ+j f+l f+r f+j v+j θ+r θ+w \
    ʃ+r ʃ+l ʃ+m ʃ+n ʃ+t ʃ+v ʃ+w s+p s+t s+k s+m s+n s+l s+w s+f s+j s+p+l s+p+r s+p+j s+t+r s+t+j s+k+r \
    s+k+w s+k+l s+k+j m+j n+j h+j l+j r+j z+w z+l t+s v+l v+r ʒ+w p+w b+w m+w n+w ʃ+t+r";
/// Vowels that never end a stressed English syllable.
const SHORT: [Sound; 6] = ["ɪ", "ɛ", "æ", "ɒ", "ʌ", "ʊ"];

/// Divides a word as people do when they spell it out for others: 'PIK-uh-DIL-ee', where a short stressed
/// vowel keeps a consonant, and not 'PIH-kuh-DIH-lee'.
pub(crate) fn syllables(word: &[Phone]) -> Vec<&[Phone]> {
    let vowels: Vec<usize> = (0..word.len()).filter(|&at| word[at].is_vowel()).collect();
    let mut parts = Vec::with_capacity(vowels.len());
    let mut start = 0;
    for pair in vowels.windows(2) {
        let (before, vowel) = (word[pair[0]], pair[1]);
        let between: Vec<Sound> = word[pair[0] + 1..vowel].iter().map(|phone| phone.sound).collect();
        let is_stressed = before.stress != Stress::None;
        let mut length = onset_length(&between, is_stressed);
        let keeps_one = is_stressed && SHORT.contains(&before.sound);
        if keeps_one && length == between.len() && !between.is_empty() && between[0] != "r" {
            length -= 1;
        }
        parts.push(&word[start..vowel - length]);
        start = vowel - length;
    }
    parts.push(&word[start..]);
    parts
}

/// How many of the consonants between two vowels open the second syllable.
fn onset_length(between: &[Sound], is_stressed_before: bool) -> usize {
    if between.len() > 1 && between[0] == "r" {
        return longest_onset(&between[1..]);
    }
    let length = longest_onset(between);
    // 'mis-ter', not 'mi-ster'.
    let divided = length > 1 && length == between.len() && is_stressed_before && between[0] == "s";
    length - usize::from(divided)
}

fn longest_onset(consonants: &[Sound]) -> usize {
    let clusters = |length: usize| {
        let wanted = consonants[consonants.len() - length..].join("+");
        ONSETS.split(' ').any(|cluster| cluster == wanted)
    };
    match (2..=consonants.len()).rev().find(|&length| clusters(length)) {
        Some(length) => length,
        None => usize::from(consonants.last().is_some_and(|last| *last != "ŋ")),
    }
}

/// Whether a syllable can begin like this.
pub(crate) fn can_begin(consonants: &[Sound]) -> bool {
    consonants.is_empty() || longest_onset(consonants) == consonants.len()
}

/// Whether a syllable can end like this. After the vowel the mouth has to close step by step.
pub(crate) fn can_end(consonants: &[Sound]) -> bool {
    // These may follow anything: 'sixths', 'glimpsed'.
    let is_tail = |sound: &Sound| ["s", "z", "t", "d", "θ"].contains(sound);
    let mut rest = consonants;
    while rest.len() > 1 && rest.last().is_some_and(is_tail) {
        rest = &rest[..rest.len() - 1];
    }
    if rest.iter().any(|sound| ["h", "w", "j"].contains(sound)) {
        return false;
    }
    rest.windows(2).all(|pair| {
        let (first, second) = (openness(pair[0]), openness(pair[1]));
        first > second || (first == 1 && second == 1)
    })
}

/// How open the mouth is.
pub(crate) fn openness(consonant: Sound) -> u8 {
    match consonant {
        "p" | "b" | "t" | "d" | "k" | "ɡ" | "tʃ" | "dʒ" => 1,
        "f" | "v" | "θ" | "ð" | "s" | "z" | "ʃ" | "ʒ" | "x" | "h" => 2,
        "m" | "n" | "ŋ" => 3,
        "l" => 4,
        "r" => 5,
        _ => 6,
    }
}
