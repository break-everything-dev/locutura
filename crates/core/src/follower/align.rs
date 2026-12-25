//! Which word of a look is which word of the passage.
//!
//! Both are walked side by side. Where they part, the nearest place is searched at which they meet
//! again; this is the edit distance of words, found greedily, because it has to be found thirty times a
//! second. Almost every look is either the same as the one before or longer by a word, and then no
//! search is needed at all.

use super::tokens::Token;
use super::word::Word;

/// The same word in the passage and in the look, by their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pair {
    pub(super) known: usize,
    pub(super) seen: usize,
}

/// How many words may be on one side only, at one place. Lines may be missing in any number.
const FARTHEST: usize = 8;

/// Finds the pairs, in order.
pub(super) fn align(known: &[Word], seen: &[Token<'_>], pairs: &mut Vec<Pair>) {
    pairs.clear();
    let mut at = Pair { known: 0, seen: 0 };
    while at.known < known.len() && at.seen < seen.len() {
        let next = Pair { known: at.known + 1, seen: at.seen + 1 };
        let equal = known[at.known].text == seen[at.seen].text;
        let similar = equal || is_similar(known, seen, at, pairs.last());
        // A similar word proves little unless the one behind it fits as well: "The" and "He".
        if equal || (similar && fits_or_ends(known, seen, next)) {
            pairs.push(at);
            at = next;
        } else if let Some(meeting) = meet_again(known, seen, at) {
            at = meeting;
        } else if similar {
            pairs.push(at);
            at = next;
        } else {
            break;
        }
    }
}

/// Whether one word may be a misreading of the other, or its beginning. Short words are only compared
/// directly behind a pair, or where the text begins.
fn is_similar(known: &[Word], seen: &[Token<'_>], at: Pair, before: Option<&Pair>) -> bool {
    let (word, token) = (&known[at.known], &seen[at.seen]);
    let in_place = before
        .map_or(at.known + at.seen == 0, |before| (before.known + 1, before.seen + 1) == (at.known, at.seen));
    word.may_be(token) || (in_place && word.is_near(token)) || is_edge(known, seen, at)
}

fn fits_or_ends(known: &[Word], seen: &[Token<'_>], at: Pair) -> bool {
    known
        .get(at.known)
        .zip(seen.get(at.seen))
        .is_none_or(|(word, token)| word.may_be(token) || word.is_near(token))
}

/// Whether this is the last word of the look and shows the beginning of the known one.
fn is_edge(known: &[Word], seen: &[Token<'_>], at: Pair) -> bool {
    at.seen + 1 == seen.len() && known[at.known].is_begun_by(&seen[at.seen])
}

/// The nearest place behind `from` at which two words in a row are the same on both sides.
fn meet_again(known: &[Word], seen: &[Token<'_>], from: Pair) -> Option<Pair> {
    // Lines get lost as a whole, and leave as a whole when the text scrolls. So the next line of one side
    // is looked for among the lines of the other first.
    let begins_known = |at: usize| at == 0 || known[at - 1].ends_line;
    let begins_seen = |at: usize| at == 0 || seen[at - 1].ends_line;
    let lines = begins_known(from.known) && begins_seen(from.seen);
    let lost = (from.known + 1..known.len()).filter(|&at| lines && begins_known(at));
    let added = (from.seen + 1..seen.len()).filter(|&at| lines && begins_seen(at));
    let line_meets = |at: &Pair| meet_at(known, seen, *at, FARTHEST);
    lost.map(|known| Pair { known, ..from })
        .find(line_meets)
        .or_else(|| added.map(|seen| Pair { seen, ..from }).find(line_meets))
        .or_else(|| words_meet_again(known, seen, from))
}

fn words_meet_again(known: &[Word], seen: &[Token<'_>], from: Pair) -> Option<Pair> {
    let fits = |lost: usize, added: usize| {
        let at = Pair { known: from.known + lost, seen: from.seen + added };
        meet_at(known, seen, at, lost.max(added)).then_some(at)
    };
    (1..=FARTHEST).find_map(|distance| {
        // One word for another is the most frequent mistake. Next, words that are there on one side only.
        fits(distance, distance)
            .or_else(|| (0..distance).find_map(|less| fits(distance, less).or_else(|| fits(less, distance))))
    })
}

fn meet_at(known: &[Word], seen: &[Token<'_>], at: Pair, distance: usize) -> bool {
    // Farther away, only equal words count: comparing letters there would cost more than it is worth. The
    // word that is being typed is never equal, and may have been read as anything at all.
    let same = |ahead: usize| match (known.get(at.known + ahead), seen.get(at.seen + ahead)) {
        (Some(word), Some(token)) => {
            word.text == token.text
                || ((distance <= 2 || !word.is_whole()) && word.may_be(token))
                || (ahead == 1 && !word.is_whole() && !word.is_sure())
        }
        _ => false,
    };
    let one_side_ends = at.known + 1 >= known.len() || at.seen + 1 >= seen.len();
    // At an end there is no second word to ask, so the one that is there must not be a small one.
    let telling = |word: &Word| distance == 1 || word.text.len() >= 4;
    same(0) && (same(1) || (one_side_ends && telling(&known[at.known])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Moment;

    fn token(text: &str) -> Token<'_> {
        Token { text, sure: 0.9, whole: true, ends_line: false, glued: false, since: Moment::default() }
    }

    fn pairs(known: &str, seen: &str) -> Vec<(usize, usize)> {
        let known: Vec<_> = known.split(' ').map(|word| Word::new(&token(word))).collect();
        let seen: Vec<_> = seen.split(' ').map(token).collect();
        let mut pairs = Vec::new();
        align(&known, &seen, &mut pairs);
        pairs.iter().map(|pair| (pair.known, pair.seen)).collect()
    }

    #[test]
    fn a_longer_text_keeps_its_words() {
        assert_eq!(pairs("the boat has", "the boat has left"), [(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn a_misread_word_is_still_that_word() {
        assert_eq!(pairs("the harbour was quiet", "the harbcur was quiet"), [(0, 0), (1, 1), (2, 2), (3, 3)]);
        assert_eq!(pairs("the harbour was quiet", "the ####### was quiet"), [(0, 0), (2, 2), (3, 3)]);
    }

    #[test]
    fn words_that_run_together_or_fall_apart_do_not_disturb_the_rest() {
        assert_eq!(pairs("a lot of boats", "alot of boats"), [(1, 0), (2, 1), (3, 2)]);
        assert_eq!(pairs("of something new here", "of some thing new here"), [(0, 0), (2, 3), (3, 4)]);
    }

    #[test]
    fn a_lost_line_is_skipped() {
        assert_eq!(
            pairs("one two three four five six seven", "one two six seven eight"),
            [(0, 0), (1, 1), (5, 2), (6, 3)]
        );
    }

    #[test]
    fn different_texts_have_nothing_in_common() {
        assert_eq!(pairs("I do not know what you mean.", "Where have you been all day?"), []);
    }
}
