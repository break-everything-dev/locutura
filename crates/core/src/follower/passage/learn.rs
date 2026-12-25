//! What a look adds to what is known about a passage.

use std::time::Duration;

use super::Passage;
use crate::Look;
use crate::follower::align::Pair;
use crate::follower::tokens::Token;
use crate::follower::word::Word;
use crate::text::has_words;

/// Looks in a row that may miss a word before it counts as gone.
const PATIENCE: u8 = 3;
/// Text that has been said and has scrolled away is forgotten beyond this number of words.
const REMEMBERED: usize = 600;

impl Passage {
    /// Learns from a look that shows this passage. `pairs` are those of [`Self::is_shown_by`].
    /// Returns how long the game has taken for each new letter, if there are any.
    pub(in crate::follower) fn learn(
        &mut self,
        look: &Look,
        seen: &[Token<'_>],
        pairs: &[Pair],
    ) -> Option<Duration> {
        self.looks += 1;
        self.top = pairs.first().map_or(0, |first| first.known);
        self.plate.read(look.name.as_deref());
        self.learn_end(seen, pairs);
        for index in (0..pairs.len()).rev() {
            let pair = pairs[index];
            self.learn_word(pair.known, &seen[pair.seen]);
            let before = index.checked_sub(1).map(|index| pairs[index]);
            let from = before.map_or(Pair { known: 0, seen: 0 }, |before| Pair {
                known: before.known + 1,
                seen: before.seen + 1,
            });
            if from != pair {
                self.learn_between(seen, from, pair);
            }
        }
        let (letters, read_before) = (letters(&self.words), self.read_at);
        let new = letters.saturating_sub(self.letters);
        if new > 0 {
            (self.letters, self.grew, self.finished) = (letters, true, false);
            self.grow(look);
        } else if look.still {
            self.comes_to_rest(look.at);
        } else {
            self.gets_ink(look.at);
        }
        self.forget();
        (new > 0).then(|| self.grown_at.since(read_before) / new as u32)
    }

    /// What has been said cannot be changed. Only the last word may still grow.
    fn learn_word(&mut self, known: usize, token: &Token<'_>) {
        let word = &mut self.words[known];
        word.ends_line = token.ends_line;
        if known >= self.said {
            word.read_again(token);
        } else if known + 1 == self.said {
            word.grow_further(token, self.said_of_last);
            if !has_words(&word.text[..self.said_of_last]) && has_words(&word.text) {
                // "..." has made no sound. "...what?" can be said as a whole.
                self.said = known;
                self.said_of_last = self.words[..known].last().map_or(0, |word| word.text.len());
            }
        }
    }

    /// What follows after the last pair is new, or takes the place of what was read wrongly.
    fn learn_end(&mut self, seen: &[Token<'_>], pairs: &[Pair]) {
        let (known, first_new) = pairs.last().map_or((0, 0), |last| (last.known + 1, last.seen + 1));
        let new = &seen[first_new..];
        if pairs.last().is_some_and(|&last| self.has_lost_last_lines(seen, last)) {
            // Better to wait for the lines than to put what follows in their place. But not forever.
            self.miss(known, self.words.len());
            if self.words.last().is_some_and(|word| word.missed >= PATIENCE) {
                self.words.extend(new.iter().map(Word::new));
            }
            return;
        }
        let replaced = new.len().min(self.words.len() - known);
        for (word, token) in (known..).zip(&new[..replaced]) {
            self.learn_word(word, token);
        }
        self.miss(known + replaced, self.words.len());
        self.words.extend(new[replaced..].iter().map(Word::new));
    }

    /// What lies between two pairs: a line that was lost before, a word that was there by mistake.
    fn learn_between(&mut self, seen: &[Token<'_>], from: Pair, to: Pair) {
        if from.known < self.said {
            return; // Too late to say anything before the words that have been said.
        }
        let (lost, added) = (to.known - from.known, to.seen - from.seen);
        let both = lost.min(added);
        for step in 0..both {
            self.words[from.known + step].read_again(&seen[from.seen + step]);
        }
        if added > both {
            let at = from.known + both;
            self.words.splice(at..at, seen[from.seen + both..to.seen].iter().map(Word::new));
            return;
        }
        self.miss(from.known + both, to.known);
    }

    /// These words were not seen although their neighbours were. A word that nobody else has read was
    /// probably never there. A whole line was probably there and got lost.
    fn miss(&mut self, from: usize, to: usize) {
        if from >= to {
            return;
        }
        let at_the_end = to == self.words.len();
        let lines = (from == 0 || self.words[from - 1].ends_line)
            && (to == self.words.len() || self.words[to - 1].ends_line);
        for known in (from.max(self.said)..to).rev() {
            let word = &mut self.words[known];
            word.missed += 1;
            if word.missed >= PATIENCE && !word.is_agreed()
                || !lines && (!word.is_agreed() || word.missed >= PATIENCE)
            {
                let word = self.words.remove(known);
                // What comes and goes at the end is a marker that blinks, and must not look like typing.
                self.letters -= if at_the_end { 0 } else { word.text.len().min(self.letters) };
            }
        }
    }

    /// Keeps the memory of games that scroll and never empty the box within limits.
    fn forget(&mut self) {
        if self.words.len() > REMEMBERED {
            let gone = (self.words.len() - REMEMBERED / 2).min(self.said);
            self.words.drain(..gone);
            self.said -= gone;
            self.top = self.top.saturating_sub(gone);
            self.letters = letters(&self.words);
        }
    }
}

fn letters(words: &[Word]) -> usize {
    words.iter().map(|word| word.text.len()).sum()
}
