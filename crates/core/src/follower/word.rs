//! What is known about one word after several looks at it.

use super::tokens::Token;
use crate::Moment;
use crate::text::{Letters, ends_sentence, has_words};

/// So sure is a recogniser of a reading that need not be seen twice.
const SURE: f32 = 0.95;

/// A word of the passage.
#[derive(Debug, Clone)]
pub(super) struct Word {
    /// The best reading so far.
    pub(super) text: String,
    /// How much more speaks for this reading than for others.
    support: f32,
    /// The highest confidence with which it was read like this.
    sure: f32,
    /// How many looks have read it exactly like this.
    agreed: u8,
    /// How many looks have seen it finished, whatever they read.
    seen_whole: u8,
    /// Looks in a row that saw its neighbours but not the word.
    pub(super) missed: u8,
    /// Whether another line follows it.
    pub(super) ends_line: bool,
    /// Whether there is no space before it.
    pub(super) glued: bool,
    /// Since when it has been there with these letters.
    pub(super) since: Moment,
}

impl Word {
    pub(super) fn new(token: &Token<'_>) -> Self {
        Self {
            text: token.text.to_owned(),
            support: token.sure,
            sure: token.sure,
            agreed: 1,
            seen_whole: u8::from(token.whole),
            missed: 0,
            ends_line: token.ends_line,
            glued: token.glued,
            since: token.since,
        }
    }

    /// Whether it has been seen with something behind it, so that no letters will be added.
    pub(super) const fn is_whole(&self) -> bool {
        self.seen_whole > 0
    }

    /// Whether it can be said: finished, and read reliably. Where the looks cannot agree, the third
    /// decides.
    pub(super) fn is_certain(&self) -> bool {
        self.is_whole() && (self.is_trusted() || self.seen_whole >= 3)
    }

    /// Whether these are the right letters, although more may follow: read the same twice, or once
    /// without any doubt.
    pub(super) fn is_trusted(&self) -> bool {
        self.is_agreed() || self.sure >= SURE
    }

    /// Whether two looks have read the same.
    pub(super) const fn is_agreed(&self) -> bool {
        self.agreed >= 2
    }

    /// Whether it is no accident that it was read: one look alone may make up words.
    pub(super) fn is_sure(&self) -> bool {
        self.is_agreed() || self.is_certain()
    }

    /// Another look at the same word. A majority decides between readings, weighted by confidence;
    /// only one reading and its lead are kept.
    pub(super) fn read_again(&mut self, token: &Token<'_>) {
        self.missed = 0;
        let is_cut = self.is_whole() && !token.whole;
        if token.text == self.text {
            self.support += token.sure;
            self.sure = self.sure.max(token.sure);
            self.agreed = self.agreed.saturating_add(1);
        } else if is_cut && self.is_sure() {
            return; // It is fading, or was cut. Nothing to be learnt from half a word.
        } else if self.has_grown_to(token) || self.support <= token.sure {
            self.text.clear();
            self.text.push_str(token.text);
            (self.support, self.sure, self.agreed) = (token.sure, token.sure, 1);
            self.since = token.since;
            if is_cut {
                self.seen_whole = 0;
            }
        } else {
            self.support -= token.sure;
        }
        self.seen_whole = self.seen_whole.saturating_add(u8::from(token.whole));
    }

    /// Follows a word that has already been said and may grow all the same: "friend." and then the
    /// quotation mark. What was said, `said` bytes, stays the beginning of it.
    pub(super) fn grow_further(&mut self, token: &Token<'_>, said: usize) {
        if token.text == self.text {
            self.agreed = self.agreed.saturating_add(1);
        } else if !self.is_whole() && token.text.starts_with(&self.text[..said]) {
            self.text.truncate(said);
            self.text.push_str(&token.text[said..]);
            (self.agreed, self.since) = (1, token.since);
        } else {
            return;
        }
        self.seen_whole = self.seen_whole.saturating_add(u8::from(token.whole));
    }

    /// The picture has not changed, so another look would have read the same.
    pub(super) fn stands(&mut self) {
        self.agreed = self.agreed.saturating_add(1);
    }

    fn has_grown_to(&self, token: &Token<'_>) -> bool {
        !self.is_whole() && (token.whole || token.text.len() > self.text.len())
    }

    /// Whether the token can be this word: the same letters but for the mistakes that recognisers
    /// make, or more of them if the word was still growing.
    pub(super) fn may_be(&self, token: &Token<'_>) -> bool {
        self.text == token.text
            || is_alike(&self.text, token.text)
            || (!self.is_whole() && begins_alike(token.text, &self.text))
    }

    /// Whether nothing of the word is missing in the token.
    pub(super) fn is_all_in(&self, token: &Token<'_>) -> bool {
        let letters = |text: &str| Letters::of(text).count();
        letters(token.text) >= letters(&self.text)
            && (ends_sentence(token.text) || !ends_sentence(&self.text))
    }

    /// Whether it is a word of up to three letters that differs in one. That proves nothing by itself, but
    /// next to a word that fits it is a misreading: "to" and "te".
    pub(super) fn is_near(&self, token: &Token<'_>) -> bool {
        let (known, seen) = (Letters::of(&self.text), Letters::of(token.text));
        known.count() == seen.count() && matches!(known.count(), 1..=3) && known.distance(&seen) <= 1
    }

    /// Whether the token shows only the beginning of this word, as it does while a game types it.
    pub(super) fn is_begun_by(&self, token: &Token<'_>) -> bool {
        !token.whole && token.text.len() < self.text.len() && begins_alike(&self.text, token.text)
    }
}

/// Whether two readings are probably of the same word: one mistake in four letters is forgiven. Words of
/// up to three letters have to be right.
fn is_alike(one: &str, other: &str) -> bool {
    // Letters take one to four bytes. A cheap way to rule out most pairs.
    if one.len() > 3 * other.len() + 8 || other.len() > 3 * one.len() + 8 {
        return false;
    }
    let (one_letters, other_letters) = (Letters::of(one), Letters::of(other));
    let longest = one_letters.count().max(other_letters.count());
    if longest == 0 {
        return !has_words(one) && !has_words(other);
    }
    let forgiven = longest / 4;
    one_letters.count().abs_diff(other_letters.count()) <= forgiven
        && one_letters.distance(&other_letters) <= forgiven
}

/// Whether `longer` begins like `shorter`, with the last letter of the latter in doubt.
fn begins_alike(longer: &str, shorter: &str) -> bool {
    let without_last = shorter.char_indices().next_back().map_or(0, |(at, _)| at);
    longer.starts_with(shorter) || (without_last > 0 && longer.starts_with(&shorter[..without_last])) || {
        let end = longer.char_indices().nth(shorter.chars().count()).map_or(longer.len(), |(at, _)| at);
        is_alike(&longer[..end], shorter)
    }
}
