//! Which words are certain while a game is still typing them.
//!
//! | File | Rule |
//! |---|---|
//! | `tokens` | what in a look is a word and what is only a marker for "next" |
//! | `word` | when a word is certain, and which of several readings wins |
//! | `align` | which word of a look is which word of the passage |
//! | `passage` | whether the same text goes on, and when it is complete |
//! | `clauses` | where the text may be cut so that it sounds right |

mod align;
mod clauses;
mod passage;
mod tokens;
mod word;

use std::time::Duration;

use self::align::Pair;
use self::passage::Passage;
use self::tokens::{Token, tokens};
use crate::{Happening, Look, Moment, PassageId};

/// The box may be empty for so long without the passage being over: pictures change, boxes blink.
const FLICKER: Duration = Duration::from_millis(350);
/// What does not fit and does not grow is the next passage if it stands for this long.
const STANDS: Duration = Duration::from_millis(250);

/// How long a letter may take at first, before the pace of the game is known.
const PER_LETTER: Duration = Duration::from_millis(50);

/// Turns looks at a growing text into clauses that can be spoken.
///
/// ```
/// use locutura_core::{Follower, Happening, Look, Moment, SeenLine};
///
/// let mut follower = Follower::default();
/// let look = |at, text| Look { at: Moment::from_millis(at), lines: vec![SeenLine::of(text)], ..Look::default() };
///
/// assert!(follower.look(&look(0, "The harbour")).is_empty());
/// assert!(follower.look(&look(50, "The harbour was quiet")).is_empty());
/// let news = follower.look(&look(100, "The harbour was quiet. Nobody"));
/// assert!(matches!(&news[1], Happening::Clause { text, .. } if text == "The harbour was quiet."));
/// ```
#[derive(Debug, Default)]
pub struct Follower {
    passages: u64,
    current: Option<Passage>,
    /// A text that does not fit the current one. It is the next passage if another look confirms it.
    rival: Option<Rival>,
    empty_since: Option<Moment>,
    now: Moment,
    /// Whether the last look saw no letters coming.
    still: bool,
    /// How long the game takes for a letter.
    letter: Duration,
    pairs: Vec<Pair>,
}

#[derive(Debug)]
struct Rival {
    passage: Passage,
    /// Whether it could also be what is left of the current passage while that fades out.
    may_be_remains: bool,
}

impl Follower {
    /// Takes note of what is in the box and says what has become certain.
    pub fn look(&mut self, look: &Look) -> Vec<Happening> {
        let mut news = Vec::new();
        self.now = self.now.max(look.at);
        self.still = look.still;
        if look.fresh_page {
            self.rival = None;
            self.leave_current(&mut news);
        }
        let seen = tokens(look);
        if seen.is_empty() {
            self.box_is_empty(&mut news);
        } else {
            let was_empty = self.empty_since.take().is_some();
            self.sort_in(look, &seen, was_empty, &mut news);
            self.hand_out(&mut news);
        }
        news
    }

    /// There is nothing to add to the last look. Saves reading the same picture again; see [`Self::due`].
    pub fn unchanged(&mut self, at: Moment) -> Vec<Happening> {
        let mut news = Vec::new();
        self.now = self.now.max(at);
        if self.empty_since.is_some() {
            self.box_is_empty(&mut news);
            return news;
        }
        if self.rival.as_ref().is_some_and(|rival| rival.passage.rests(self.now) >= STANDS) {
            self.turn_to_rival(&mut news);
        }
        if let Some(current) = &mut self.current {
            current.stands();
            if !self.still {
                current.gets_ink(self.now);
            }
        }
        self.hand_out(&mut news);
        news
    }

    /// Forgets the text that is in the box, as if nobody had looked yet. For when somebody looks elsewhere from
    /// now on: what is there comes as a new passage.
    pub fn forget(&mut self) {
        (self.current, self.rival, self.empty_since) = (None, None, None);
    }

    /// When to call [`Self::unchanged`] if the picture does not change until then: only time can tell
    /// that a text is complete. Nothing if there is nothing to wait for.
    pub fn due(&self) -> Option<Moment> {
        if let Some(since) = self.empty_since {
            return self.current.is_some().then(|| since + FLICKER);
        }
        if self.rival.is_some() {
            return Some(self.now + STANDS);
        }
        let current = self.current.as_ref().filter(|current| !current.is_finished())?;
        current.dues(self.letter).into_iter().filter(|&due| due > self.now).min()
    }

    fn box_is_empty(&mut self, news: &mut Vec<Happening>) {
        let since = *self.empty_since.get_or_insert(self.now);
        self.rival = None;
        if self.now.since(since) >= FLICKER {
            self.leave_current(news);
        }
    }

    fn leave_current(&mut self, news: &mut Vec<Happening>) {
        if let Some(gone) = self.current.take() {
            gone.leave(news);
        }
    }

    /// Finds out whether the look shows the current passage or the next one, and learns from it.
    fn sort_in(&mut self, look: &Look, seen: &[Token<'_>], was_empty: bool, news: &mut Vec<Happening>) {
        let Some(current) = &mut self.current else {
            self.begin(Passage::new(look, seen));
            return;
        };
        let name = look.name.as_deref();
        // If the look before did not fit, this one has to fit well: the next passage may be on its way to
        // the same words.
        let shown = current.is_shown_by(seen, &mut self.pairs)
            && (self.rival.is_none() || current.is_all_in(seen, &self.pairs));
        if shown && !current.is_said_by_another(name, seen) {
            let letter = current.learn(look, seen, &self.pairs);
            self.rival = None;
            self.time_letters(letter);
            return;
        }
        // Nobody clears a box to show the same text again, and nobody else speaks in the same passage.
        let surely = was_empty || current.has_other_name(name);
        let may_be_remains = !self.pairs.is_empty() && !current.is_shorter_than(seen);
        // Somebody else goes on below the text that is there already.
        let above = if shown { current.lines_above(seen, &self.pairs) } else { 0 };
        let confirmed = match &mut self.rival {
            // A game types downwards. If something has come above the rival, that was only a part.
            Some(rival)
                if rival.passage.is_shown_by(seen, &mut self.pairs)
                    && self.pairs.first() == Some(&Pair { known: 0, seen: 0 }) =>
            {
                rival.passage.learn(look, seen, &self.pairs);
                !rival.may_be_remains || rival.passage.has_grown() || rival.passage.rests(self.now) >= STANDS
            }
            _ => {
                let passage = Passage::new(look, seen).below(above);
                self.rival = Some(Rival { passage, may_be_remains });
                false
            }
        };
        if surely || confirmed {
            self.turn_to_rival(news);
        }
    }

    fn turn_to_rival(&mut self, news: &mut Vec<Happening>) {
        self.leave_current(news);
        if let Some(rival) = self.rival.take() {
            self.begin(rival.passage);
        }
    }

    fn begin(&mut self, mut passage: Passage) {
        self.passages += 1;
        passage.id = PassageId(self.passages);
        self.current = Some(passage);
    }

    /// Learns the pace of the typing. Pauses count for little.
    fn time_letters(&mut self, letter: Option<Duration>) {
        self.letter = match letter {
            None => self.letter,
            Some(letter) if self.letter.is_zero() => letter.min(PER_LETTER),
            Some(letter) => (self.letter * 7 + letter.min(self.letter * 2)) / 8,
        };
    }

    fn hand_out(&mut self, news: &mut Vec<Happening>) {
        if let Some(current) = &mut self.current {
            current.hand_out(self.now, self.letter, news);
        }
    }
}
