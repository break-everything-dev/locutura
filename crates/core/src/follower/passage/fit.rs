//! Whether a look shows this passage or another one.
//!
//! The words of a look that are not in the passage, and those of the passage that are not in the look,
//! speak against it, unless there is an ordinary reason: the game has typed more, a line got lost or has
//! scrolled away, a word was read only once and wrongly. If more than one word in four speaks against
//! it, the look shows something else.

use std::ops::Range;

use super::Passage;
use crate::follower::align::{Pair, align};
use crate::follower::tokens::Token;
use crate::follower::word::Word;
use crate::text::closes;

impl Passage {
    /// Whether the look shows this passage: all of it, or more, or without lines that were lost or have
    /// scrolled away. Leaves the pairs of equal words in `pairs`.
    pub(in crate::follower) fn is_shown_by(&self, seen: &[Token<'_>], pairs: &mut Vec<Pair>) -> bool {
        align(&self.words, seen, pairs);
        let (Some(&first), Some(&last)) = (pairs.first(), pairs.last()) else {
            // Of the first letter the recogniser often makes something else.
            return self.said == 0 && self.words.len() == 1 && !self.words[0].is_whole();
        };
        let mut odd = 0;
        // Above the first pair: lines that have scrolled away, or one that was lost before.
        if first != (Pair { known: 0, seen: 0 }) {
            odd += self.odd_between(seen, Pair { known: 0, seen: 0 }, first);
            let scrolled = first.known > 0;
            let line_goes_on = last.seen + 1 < seen.len() && !seen[last.seen].ends_line;
            // The next passage may begin with the words with which this one ends. A line that has
            // scrolled is whole, and nothing is added to it any more.
            if scrolled && (!self.is_equal(seen, pairs) || (self.finished && line_goes_on)) {
                odd += 3;
            }
        }
        for two in pairs.windows(2) {
            let after = Pair { known: two[0].known + 1, seen: two[0].seen + 1 };
            odd += self.odd_between(seen, after, two[1]);
        }
        odd += self.odd_at_the_end(seen, last);
        odd * 3 <= pairs.len()
    }

    pub(in crate::follower) fn is_shorter_than(&self, seen: &[Token<'_>]) -> bool {
        self.letters < seen.iter().map(|token| token.text.len()).sum()
    }

    /// Whether nothing is missing at its end. To be asked after [`Self::is_shown_by`].
    pub(in crate::follower) fn is_all_in(&self, seen: &[Token<'_>], pairs: &[Pair]) -> bool {
        pairs.last().is_some_and(|last| {
            let behind = &self.words[last.known + 1..];
            !behind.iter().any(Word::is_sure)
                && seen[last.seen].text.len() >= self.words[last.known].text.len()
        })
    }

    /// How many words of the look are this passage, if it is there in full and something new begins on a
    /// line below it. To be asked after [`Self::is_shown_by`].
    pub(in crate::follower) fn lines_above(&self, seen: &[Token<'_>], pairs: &[Pair]) -> usize {
        let last =
            pairs.last().filter(|last| last.known + 1 == self.words.len() && seen[last.seen].ends_line);
        last.map_or(0, |last| last.seen + 1)
    }

    /// Whether three words, or all of the few that there are, are exactly the same. The one that is being
    /// typed may have grown.
    fn is_equal(&self, seen: &[Token<'_>], pairs: &[Pair]) -> bool {
        let is_same = |pair: &&Pair| {
            let (word, token) = (&self.words[pair.known], &seen[pair.seen]);
            word.text == token.text || (!word.is_whole() && word.may_be(token))
        };
        let equal = pairs.iter().filter(is_same).count();
        equal >= pairs.len().min(3)
    }

    /// How many words between two pairs speak against this passage. Whole lines do not: they get lost.
    fn odd_between(&self, seen: &[Token<'_>], from: Pair, to: Pair) -> usize {
        let (lost, added) = (to.known - from.known, to.seen - from.seen);
        let begins_line = |at: usize| at == 0 || self.words[at - 1].ends_line;
        let begins_seen_line = |at: usize| at == 0 || seen[at - 1].ends_line;
        let lines_lost = begins_line(from.known) && begins_line(to.known);
        let lines_added = begins_seen_line(from.seen) && begins_seen_line(to.seen);
        match (lost, added) {
            (_, 0) if lines_lost => 0,
            (0, _) if lines_added => 0,
            // The word at the edge was read as anything, and happens to resemble a later one.
            (0, _) if to.known + 1 == self.words.len() && !self.words[to.known].is_whole() => 0,
            _ => self.weighed(from.known..to.known, added),
        }
    }

    /// How many words speak against the passage where `known` ones have been replaced by `added` others.
    /// Those that were read only once do not count: it is more likely that they were read wrongly.
    fn weighed(&self, known: Range<usize>, added: usize) -> usize {
        let sure =
            self.words[known.clone()].iter().filter(|word| word.is_certain() || word.is_agreed()).count();
        if sure == 0 && !known.is_empty() { 0 } else { sure.max(added) }
    }

    /// The same for what comes after the last pair. A passage only ever gets longer.
    fn odd_at_the_end(&self, seen: &[Token<'_>], last: Pair) -> usize {
        let word = &self.words[last.known];
        let cut_short = word.is_whole() || word.is_agreed();
        let shortened = usize::from(cut_short && word.is_begun_by(&seen[last.seen]));
        let (left, added) = (last.known + 1..self.words.len(), seen.len() - last.seen - 1);
        if left.is_empty() {
            // "I know." does not become "I know what you mean." The next passage begins like this one.
            let resumed = self.finished && added > 0 && ends_sentence(&word.text);
            let replaced = resumed && !ends_sentence(seen[last.seen].text);
            return if replaced { seen.len() } else { shortened };
        }
        if (added == 0 && word.ends_line && shortened == 0) || self.has_lost_last_lines(seen, last) {
            return 0;
        }
        // The word at the edge may have been read as anything.
        let edge = usize::from(!self.words[left.end - 1].is_whole());
        let left = left.start..left.end - edge;
        shortened + if left.is_empty() { 0 } else { self.weighed(left, added) }
    }

    /// Whether a line was lost just when the next one began. No other passage would begin with a whole
    /// line of this one while the game is still typing it.
    pub(super) fn has_lost_last_lines(&self, seen: &[Token<'_>], last: Pair) -> bool {
        let left = self.words[last.known + 1..].iter().any(Word::is_sure);
        let new_line = self.words[last.known].ends_line && seen[last.seen].ends_line;
        left && new_line && last.known >= 3 && !self.finished
    }
}

fn ends_sentence(word: &str) -> bool {
    word.trim_end_matches(closes).ends_with(['.', '!', '?', '…'])
}
