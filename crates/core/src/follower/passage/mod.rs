//! What is known about the text in the box, put together from all looks at it, and what of it can be
//! handed out.
//!
//! | File | Rule |
//! |---|---|
//! | `fit` | whether a look shows this passage or another one |
//! | `learn` | what a look adds to what is known |
//! | `plate` | which of several readings of the name counts |

mod fit;
mod learn;
mod plate;

use std::time::Duration;

use self::plate::Plate;
use super::clauses::{Typing, cut, joined};
use super::tokens::Token;
use super::word::Word;
use crate::text::{closes, has_words};
use crate::{Happening, Look, Moment, PassageId};

/// Letters come faster than this, even in games that type slowly. What stands still for longer is a
/// pause that the game makes on purpose, or the end.
const PAUSE: Duration = Duration::from_millis(250);
/// After this time without a new letter the text is complete.
const COMPLETE: Duration = Duration::from_millis(700);
/// The same for a text that was there at once: a game that types would have added something by now.
const COMPLETE_AT_ONCE: Duration = Duration::from_millis(300);

/// What [`crate::Look::still`] promises about the time before the look.
const STILL: Duration = Duration::from_millis(120);
/// For so long, ink without new words may be a long word that a slow game is typing. After that it is
/// something else that moves, such as a marker.
const LONG_WORD: Duration = Duration::from_secs(2);

/// The text in the box since it was last replaced.
#[derive(Debug)]
pub(super) struct Passage {
    pub(super) id: PassageId,
    words: Vec<Word>,
    /// The first word that is still in the box. Those before it have scrolled away.
    top: usize,
    /// So many of the words have been handed out.
    said: usize,
    /// So much of the last of them, in bytes.
    said_of_last: usize,
    plate: Plate,
    looks: u32,
    /// The largest number of letters seen so far. More of them means that the game is typing.
    letters: usize,
    /// When the last letter came, whether it could be read or not.
    grown_at: Moment,
    /// When there were new words to be read.
    read_at: Moment,
    grew: bool,
    /// Whether anybody has been told that it exists.
    announced: bool,
    /// Whether it was complete, and nothing has been added since.
    finished: bool,
    /// Whether nothing has been handed out since the page began.
    fresh: bool,
}

impl Passage {
    /// A passage of which nothing is known but this look.
    pub(super) fn new(look: &Look, seen: &[Token<'_>]) -> Self {
        let mut passage = Self {
            id: PassageId(0),
            words: seen.iter().map(Word::new).collect(),
            top: 0,
            said: 0,
            said_of_last: 0,
            plate: Plate::new(look.name.as_deref()),
            looks: 1,
            letters: seen.iter().map(|token| token.text.len()).sum(),
            grown_at: Moment::default(),
            read_at: Moment::default(),
            grew: false,
            announced: false,
            finished: false,
            fresh: true,
        };
        passage.grow(look);
        passage
    }

    /// The look has new words.
    fn grow(&mut self, look: &Look) {
        (self.read_at, self.grown_at) = (look.at, look.at);
        if look.still {
            self.comes_to_rest(look.at);
            self.stands();
        }
    }

    /// The picture is still, so the last letter came some time before the look.
    fn comes_to_rest(&mut self, at: Moment) {
        self.grown_at = self.grown_at.min(Moment(at.0.saturating_sub(STILL)));
    }

    /// The picture is the same as at the last look, so another one would have read the same.
    pub(super) fn stands(&mut self) {
        self.looks += 1;
        for word in &mut self.words[self.said..] {
            word.stands();
        }
    }

    /// Letters are coming that cannot be read yet.
    pub(super) fn gets_ink(&mut self, at: Moment) {
        if at.since(self.read_at) < LONG_WORD {
            self.grown_at = at;
        }
    }

    /// The same without its first words, because they belong to the passage before.
    pub(super) fn below(mut self, words: usize) -> Self {
        self.said = words;
        self.said_of_last = self.words[..words].last().map_or(0, |word| word.text.len());
        self
    }

    pub(super) const fn has_grown(&self) -> bool {
        self.grew
    }

    /// Whether the plate has shown another name for a while although the text is the same: two people
    /// who say the same thing one after the other. If the text has grown as well, one look is enough.
    pub(super) fn is_said_by_another(&mut self, name: Option<&str>, seen: &[Token<'_>]) -> bool {
        let strange = self.plate.strange(name);
        let grows = self.is_shorter_than(seen);
        self.finished && if grows { self.plate.differs(name) } else { strange }
    }

    pub(super) fn has_other_name(&self, name: Option<&str>) -> bool {
        self.plate.differs(name)
    }

    /// How long it has been since the last new letter.
    pub(super) fn rests(&self, now: Moment) -> Duration {
        now.since(self.grown_at)
    }

    /// The moments at which something may be due although no letter comes.
    pub(super) fn dues(&self, letter: Duration) -> [Moment; 3] {
        [
            self.grown_at + settled_after(letter),
            self.grown_at + PAUSE,
            self.grown_at + self.complete_after(letter),
        ]
    }

    pub(super) const fn is_finished(&self) -> bool {
        self.finished
    }

    /// `letter` is how long the game takes for one.
    fn complete_after(&self, letter: Duration) -> Duration {
        if self.grew { COMPLETE.max(letter * 4) } else { COMPLETE_AT_ONCE }
    }

    /// Hands out what has become certain.
    pub(super) fn hand_out(&mut self, now: Moment, letter: Duration, out: &mut Vec<Happening>) {
        let rests = self.rests(now);
        if self.looks < 2 {
            return; // One look may have missed a line, and nobody would know.
        }
        let typing = match rests {
            _ if rests >= self.complete_after(letter) => Typing::Over,
            _ if rests >= PAUSE => Typing::Pauses,
            _ => Typing::Goes,
        };
        self.say_rest_of_last_word(typing, out);
        let settled = rests >= settled_after(letter);
        let edge =
            self.words.len().checked_sub(1).filter(|&last| settled || !self.words[last].text.ends_with('.'));
        let certain = |(index, word): (usize, &Word)| {
            typing == Typing::Over || word.is_certain() || (Some(index) == edge && word.is_trusted())
        };
        let until = (self.said..self.words.len()).find(|&index| !certain((index, &self.words[index])));
        self.say_until(until.unwrap_or(self.words.len()), typing, out);
        if typing == Typing::Over && !self.finished {
            self.announce(out);
            out.push(Happening::Finished { passage: self.id });
            (self.finished, self.fresh) = (true, true);
        }
    }

    /// Hands out what is left and says goodbye. Words that only one look has read are left out: they may
    /// have been cut, or no words at all.
    pub(super) fn leave(mut self, out: &mut Vec<Happening>) {
        if self.looks >= 2 {
            let unsaid = self.words[self.said..].iter().take_while(|word| word.is_sure()).count();
            self.say_until(self.said + unsaid, Typing::Over, out);
        }
        if self.announced {
            out.push(Happening::Gone { passage: self.id });
        }
    }

    fn say_until(&mut self, until: usize, typing: Typing, out: &mut Vec<Happening>) {
        while let Some(cut) = cut(&self.words, self.said, until, self.fresh, typing) {
            self.announce(out);
            let words = &self.words[self.said..cut.end];
            out.push(Happening::Clause {
                passage: self.id,
                text: joined(words),
                ends_sentence: cut.ends_sentence,
                own_line: cut.own_line,
                since: words.iter().map(|word| word.since).max().unwrap_or_default(),
            });
            (self.said, self.fresh) = (cut.end, false);
            self.said_of_last = self.words[cut.end - 1].text.len();
        }
    }

    /// A word that has been said may have grown since. Of the marks that can come late, only quotation
    /// marks and brackets matter: they tell who says what follows. Letters are said once there are no more.
    fn say_rest_of_last_word(&mut self, typing: Typing, out: &mut Vec<Happening>) {
        let Some(last) = self.said.checked_sub(1).map(|last| &self.words[last]) else { return };
        let rest = last.text.get(self.said_of_last..).unwrap_or_default();
        let text = if has_words(rest) { rest } else { rest.trim_start_matches(|c| !closes(c)) };
        let complete = last.is_whole() || typing == Typing::Over;
        if text.is_empty() || (has_words(text) && !(complete && last.is_agreed())) {
            return;
        }
        let (text, since) = (text.to_owned(), last.since);
        self.said_of_last = last.text.len();
        out.push(Happening::Clause { passage: self.id, text, ends_sentence: true, own_line: false, since });
    }

    fn announce(&mut self, out: &mut Vec<Happening>) {
        if !self.announced {
            self.announced = true;
            out.push(Happening::Began { passage: self.id, name: self.plate.name.clone() });
        }
    }
}

/// A full stop at the growing edge is one if nothing has been added for as long as a letter takes.
/// Without this, every "Wait..." would be said as "Wait."
fn settled_after(letter: Duration) -> Duration {
    letter.min(PAUSE)
}
