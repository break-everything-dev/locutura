//! How an English reader would say a word that nobody told them about.
//!
//! Readers go by the words they know: after 'Beau-' comes no 'byoo' in 'Beaufort'. So does this. It counts in
//! the dictionary which sounds stand for which letters after which others, up to three groups of letters
//! back (a joint n-gram model with Kneser-Ney smoothing), and looks for the likeliest sounds of the whole
//! word. Of dictionary words that were kept from it, it gets two of three completely right and 92 of 100
//! sounds. Longer memories do no better.

use std::{collections::HashMap, sync::LazyLock};

use super::{
    dictionary::{Dictionary, Group, dictionary, sounds_of},
    phone::Word,
};

/// Groups of letters that are looked at together.
const ORDER: usize = 4;
/// Bits for the number of a group.
const BITS: usize = 10;
const DISCOUNT: f64 = 0.75;
/// Beginnings that are followed up at the same time,
const BEAM: usize = 16;
/// unless they are this much less likely than the best, as a logarithm.
const HOPELESS: f64 = 6.0;
/// The end of a word, as a number of its own.
const END: u64 = (1 << BITS) - 1;
const CONTEXT: u64 = (1 << (BITS * (ORDER - 1))) - 1;

/// Guesses how the letters of a word are said. Only `a` to `z`; nothing comes out if there are others.
pub(crate) fn guess(word: &str) -> Option<Word> {
    static MODEL: LazyLock<Model> = LazyLock::new(|| Model::learn(dictionary()));
    MODEL.best(word)
}

struct Model {
    groups: &'static [Group],
    by_letters: HashMap<&'static str, Vec<u64>>,
    /// For contexts of no group, of one group, and so on.
    levels: Vec<Level>,
}

/// How often each group follows each context of one length.
struct Level {
    /// A context with the group that follows it, sorted, and how often.
    grams: Vec<u64>,
    counts: Vec<u32>,
    contexts: Vec<u64>,
    /// How often each context occurs, and how many different groups follow it.
    totals: Vec<(u32, u32)>,
}

/// The beginning of a word and one way to say it.
#[derive(Clone)]
struct Path {
    score: f64,
    context: u64,
    groups: Vec<u16>,
}

impl Model {
    fn learn(words: &'static Dictionary) -> Self {
        let mut by_letters: HashMap<&str, Vec<u64>> = HashMap::new();
        for (number, group) in (0..).zip(&words.groups) {
            if !group.letters.is_empty() && !names_its_letter(group) {
                by_letters.entry(&group.letters).or_default().push(number);
            }
        }
        let mut seen = Vec::with_capacity(words.numbers.len());
        let mut gram = 0;
        for &number in &words.numbers {
            gram = (gram << BITS) & (CONTEXT << BITS) | if number == 0 { END } else { u64::from(number) };
            seen.push(gram);
            if number == 0 {
                gram = 0;
            }
        }
        seen.sort_unstable();
        let mut levels = Vec::with_capacity(ORDER);
        for length in (0..ORDER).rev() {
            let level = Level::count(&seen);
            // Shorter contexts count how many different neighbours a group has, not how often it occurs.
            seen = level.grams.iter().map(|gram| gram & ((1 << (BITS * length)) - 1)).collect();
            seen.sort_unstable();
            levels.push(level);
        }
        levels.reverse();
        Self { groups: &words.groups, by_letters, levels }
    }

    fn best(&self, word: &str) -> Option<Word> {
        if word.is_empty() || !word.bytes().all(|letter| letter.is_ascii_lowercase()) {
            return None;
        }
        let mut beams: Vec<Vec<Path>> = vec![Vec::new(); word.len() + 1];
        beams[0].push(Path { score: 0.0, context: 0, groups: Vec::new() });
        for at in 0..word.len() {
            let mut paths = std::mem::take(&mut beams[at]);
            paths.sort_by(|a, b| b.score.total_cmp(&a.score));
            paths.truncate(BEAM);
            let hopeless = paths.first()?.score - HOPELESS;
            for path in paths.iter().filter(|path| path.score >= hopeless) {
                for end in at + 1..=(at + 2).min(word.len()) {
                    for &number in self.by_letters.get(&word[at..end]).into_iter().flatten() {
                        let mut groups = path.groups.clone();
                        groups.push(number as u16);
                        let score = path.score + self.chance(path.context, number).ln();
                        let context = (path.context << BITS | number) & CONTEXT;
                        beams[end].push(Path { score, context, groups });
                    }
                }
            }
        }
        let whole = |path: &Path| path.score + self.chance(path.context, END).ln();
        let best = beams.pop()?.into_iter().max_by(|a, b| whole(a).total_cmp(&whole(b)))?;
        let groups: Vec<&Group> =
            best.groups.iter().map(|&number| &self.groups[usize::from(number)]).collect();
        Some(sounds_of(&groups)).filter(|word| !word.is_empty())
    }

    /// How likely the group is after the context: what was counted, less a little for what was never seen.
    fn chance(&self, context: u64, number: u64) -> f64 {
        let mut chance = 1.0 / self.groups.len() as f64;
        for (length, level) in self.levels.iter().enumerate() {
            let shorter = context & ((1 << (BITS * length)) - 1);
            let Ok(place) = level.contexts.binary_search(&shorter) else { break };
            let (total, kinds) = level.totals[place];
            let count =
                level.grams.binary_search(&(shorter << BITS | number)).map_or(0, |at| level.counts[at]);
            let spared = DISCOUNT * f64::from(kinds) * chance;
            chance = ((f64::from(count) - DISCOUNT).max(0.0) + spared) / f64::from(total);
        }
        chance
    }
}

impl Level {
    /// Counts what is sorted already.
    fn count(seen: &[u64]) -> Self {
        let mut level =
            Self { grams: Vec::new(), counts: Vec::new(), contexts: Vec::new(), totals: Vec::new() };
        for same in seen.chunk_by(|a, b| a == b) {
            level.grams.push(same[0]);
            level.counts.push(same.len() as u32);
        }
        let mut at = 0;
        for followers in level.grams.chunk_by(|a, b| a >> BITS == b >> BITS) {
            let end = at + followers.len();
            level.contexts.push(followers[0] >> BITS);
            level.totals.push((level.counts[at..end].iter().sum(), followers.len() as u32));
            at = end;
        }
        level
    }
}

/// Whether a consonant stands for a full vowel, as the b does in 'TV' and 'BBC'. The dictionary has such words,
/// but nobody should learn from them.
fn names_its_letter(group: &Group) -> bool {
    let has_vowel = group.letters.contains(['a', 'e', 'i', 'o', 'u', 'y']);
    let is_full = |sign: &String| {
        sign.ends_with(|end: char| end.is_ascii_digit()) && !["AH0", "ER0", "IH0"].contains(&sign.as_str())
    };
    !has_vowel && group.signs.iter().any(is_full)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    #[test]
    fn an_invented_name_is_read_like_english() {
        assert_eq!(written(&guess("quorvath").unwrap()), "kwˈɔːrvəθ");
    }

    #[test]
    fn whatever_is_not_a_plain_letter_is_no_word() {
        assert_eq!(guess("k9"), None);
        assert_eq!(guess(""), None);
    }
}
