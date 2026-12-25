//! What stands in the text box since it was last emptied, and how much of it has been read.
//!
//! | File | Rule |
//! |---|---|
//! | `line` | which part of a line can be read, and what it says |
//! | `words` | where a word ends |
//! | `pace` | whether the game is still typing |
//! | `turn` | whether this is still the same page |

mod line;
mod pace;
mod turn;
mod words;

use std::time::Duration;

use locutura_core::{Moment, PixelArea, SeenLine};

use self::line::{Line, Until};
use self::pace::{Front, Pace};
pub(crate) use self::turn::Found;
use self::turn::{Fit, fit};
pub(crate) use self::words::is_blankless;
use tracing::debug;

use crate::SightError;
use crate::ink::Style;
use crate::networks::Reading;

/// The text in the box.
#[derive(Debug, Default)]
pub(crate) struct Page {
    lines: Vec<Line>,
    pace: Pace,
    /// Since when the ink has not looked like this page. One bad picture does not end a page.
    doubted: Option<Moment>,
    /// Since when a word waits for a second one to be read with it.
    waits: Option<Moment>,
    /// Whether the text has come to rest, and nothing but a marker has been added since.
    rested: bool,
    /// Whether there is such a marker: a small mark that has appeared after the text had come to rest.
    marker: bool,
    /// The page before, if this one may still be the same.
    before: Option<Before>,
}

/// What is remembered of a page that has gone.
#[derive(Debug)]
struct Before {
    words: Vec<String>,
    /// How long its lines were together.
    ink: u32,
}

/// What a look has shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Nothing that matters.
    None,
    /// The text has grown.
    Grown,
    /// It may be another page. The next look decides.
    Doubt,
    /// All text has gone.
    Emptied,
    /// Another text stands there, or is beginning to.
    Turned,
}

/// So long a page may look different before it counts as another one.
const DOUBT: Duration = Duration::from_millis(25);
/// So long a word waits for a second one. Two are read better than one.
const COMPANY: Duration = Duration::from_millis(250);

impl Page {
    /// Compares the ink of a look with what is known.
    pub(crate) fn see(&mut self, found: &[Found<'_>], style: &Style, at: Moment) -> Change {
        if self.lines.is_empty() && found.is_empty() {
            return Change::None;
        }
        let fits = if self.lines.is_empty() { None } else { fit(&self.lines, found, style.em) };
        let Some(fits) = fits else {
            if !self.lines.is_empty() && at.since(*self.doubted.get_or_insert(at)) < DOUBT {
                return Change::Doubt;
            }
            debug!(known = self.lines.len(), now = found.len(), "the text has gone");
            return self.turn(found, style, at);
        };
        if self.jumps(found, &fits, style) {
            debug!("the text has become much longer all at once");
            return self.turn(found, style, at);
        }
        self.doubted = None;
        self.lines.drain(..fits.scrolled);
        let mut next = 0;
        for (found, known) in found.iter().zip(fits.lines) {
            if let Some(known) = known {
                next = known - fits.scrolled;
                self.lines[next].see(found, at);
                next += 1;
            } else if next == self.lines.len() {
                self.lines.push(Line::new(found, at));
                next += 1;
            }
            // A line that appears between two others is dirt: games write from top to bottom.
        }
        if self.advance(style, at) { Change::Grown } else { Change::None }
    }

    /// Whether much is added at once to a line at whose end the text had come to rest. A game that shows
    /// its texts all at once has more likely put another one in its place. The words will tell.
    fn jumps(&self, found: &[Found<'_>], fits: &Fit, style: &Style) -> bool {
        /// In em. Nothing is typed as fast as this from one look to the next.
        const MUCH: f32 = 5.0;

        let last = fits.lines.iter().position(|&line| line == Some(self.lines.len() - 1));
        let (Some(found), Some(known)) = (last.map(|last| &found[last]), self.lines.last()) else {
            return false;
        };
        let now = found.stretches[found.stretches.len() - 1].right - found.stretches[0].left;
        self.rested && now as f32 > MUCH.mul_add(style.em, (known.right() - known.left()) as f32)
    }

    fn turn(&mut self, found: &[Found<'_>], style: &Style, at: Moment) -> Change {
        let ink = |lines: &[Line]| lines.iter().map(|line| line.right() - line.left()).sum::<u32>();
        if !self.lines.is_empty() {
            self.before = Some(Before { words: self.words().collect(), ink: ink(&self.lines) });
        }
        let lines: Vec<_> = found.iter().map(|found| Line::new(found, at)).collect();
        // A new page begins small. If as much stands there as before, only the words can tell, and if the
        // box has only blinked, the old page comes back.
        if !lines.is_empty() {
            let now = ink(&lines);
            self.before = self.before.take().filter(|before| now * 5 > before.ink * 3);
        }
        (self.lines, self.doubted, self.waits) = (lines, None, None);
        (self.rested, self.marker) = (false, false);
        self.pace.begin_page(at);
        if self.lines.is_empty() {
            return Change::Emptied;
        }
        self.advance(style, at);
        Change::Turned
    }

    /// Whether the text that stands there now is certainly another one than before. Nothing as long as
    /// that cannot be said.
    pub(crate) fn is_another(&mut self) -> Option<bool> {
        let Some(before) = &self.before else { return Some(true) };
        let now: Vec<_> = self.words().collect();
        now.first()?;
        // The last word may not have had all its letters.
        let last = before.words.len().saturating_sub(1);
        let mut words = now.iter().zip(&before.words).enumerate();
        let same = words
            .all(|(at, (now, before))| now == before || (at == last && now.starts_with(before.as_str())));
        self.before = None;
        Some(!same)
    }

    /// Notes how far the text has come.
    fn advance(&mut self, style: &Style, at: Moment) -> bool {
        let Some(last) = self.lines.last() else { return false };
        // What is there when the text comes to rest is its last word, however short.
        self.marker = self.rested && is_marker(last, style);
        if self.marker {
            return false;
        }
        let quiet = self.pace.rests(at);
        let length = (last.right() - last.left()) as f32 / style.em;
        let grown = self.pace.see(Front { lines: self.lines.len(), length }, at);
        self.rested = (self.rested || quiet) && !grown;
        grown
    }

    /// Reads whatever is complete and has not been read. Returns whether there was anything.
    pub(crate) fn read(
        &mut self,
        style: &Style,
        at: Moment,
        mut recognise: impl FnMut(PixelArea) -> Result<Reading, SightError>,
    ) -> Result<bool, SightError> {
        let rests = self.pace.rests(at);
        let count = self.lines.len();
        let mut any = false;
        let mut waits = false;
        for (number, line) in self.lines.iter_mut().enumerate() {
            let is_last = number + 1 == count;
            if self.marker && is_last {
                continue;
            }
            let until = if is_last && !rests { Until::LastBlank } else { Until::End { is_last } };
            let pieces = line.unread(style, until, at);
            // A voice can go on when a clause is complete, so its last word waits for nobody.
            let may_wait = |piece| !line.ends_clause(piece) && !style.blankless;
            let alone = pieces.len() == 1 && until == Until::LastBlank && may_wait(&pieces[0]);
            if alone && at.since(*self.waits.get_or_insert(at)) < COMPANY {
                waits = true;
                continue;
            }
            if !pieces.is_empty() {
                line.read(&pieces, until, style, &mut recognise)?;
                any = true;
            }
        }
        if !waits {
            self.waits = None;
        }
        Ok(any)
    }

    /// When something may be due although the picture does not change.
    pub(crate) fn due(&self, at: Moment) -> Option<Moment> {
        let doubt = self.doubted.map(|since| since + DOUBT);
        let company = self.waits.map(|since| since + COMPANY);
        let rest = (!self.lines.is_empty()).then(|| self.pace.rests_at()).filter(|&rests| rests > at);
        [doubt, company, rest].into_iter().flatten().min()
    }

    pub(crate) fn rests(&self, at: Moment) -> bool {
        self.pace.rests(at)
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Takes over what the same picture shows after the style has been learnt anew. Lines of which more
    /// can be seen now are read again.
    pub(crate) fn see_again(&mut self, found: &[Found<'_>], style: &Style, at: Moment) {
        let width = |line: &Line| line.stretches.iter().map(|stretch| stretch.width()).sum::<u32>() as f32;
        let mut known = std::mem::take(&mut self.lines).into_iter().peekable();
        for found in found {
            let same = |line: &Line| found.top < line.bottom && line.top < found.bottom;
            while known.next_if(|line| line.bottom <= found.top).is_some() {}
            let line = match known.next_if(same) {
                Some(mut line) => {
                    let (before, left) = (width(&line), line.left());
                    line.see(found, at);
                    if (width(&line) - before).abs() > 0.5 * style.em || line.left().abs_diff(left) > 2 {
                        line.forget();
                    }
                    line
                }
                None => Line::new(found, at),
            };
            self.lines.push(line);
        }
        // The game has not typed anything meanwhile.
        for line in &mut self.lines {
            line.settle();
        }
        if let Some(last) = self.lines.last() {
            let length = (last.right() - last.left()) as f32 / style.em;
            self.pace.correct(Front { lines: self.lines.len(), length });
        }
    }

    /// The lines as far as they have been read.
    pub(crate) fn seen(&self) -> Vec<SeenLine> {
        let count = self.lines.len();
        let seen = self.lines.iter().enumerate().map(|(number, line)| line.seen(number + 1 == count));
        // Specks in a moving picture may look like a line of their own.
        let says_something = |letter: char| letter.is_alphanumeric() || ".…!?！？".contains(letter);
        seen.filter(|line| line.words.iter().any(|word| word.text.contains(says_something))).collect()
    }

    fn words(&self) -> impl Iterator<Item = String> {
        self.seen().into_iter().flat_map(|line| line.words).map(|word| word.text)
    }

    /// How sure the recogniser was of the page on average, and of how many letters.
    pub(crate) fn confidence(&self) -> (f32, usize) {
        let (sum, count) = self
            .lines
            .iter()
            .map(Line::confidence)
            .fold((0.0, 0), |all, line| (all.0 + line.0, all.1 + line.1));
        (sum / count.max(1) as f32, count)
    }
}

/// Whether all that is new in a line is one small mark: the sign for "next", which appears once the text
/// is complete.
fn is_marker(line: &Line, style: &Style) -> bool {
    if line.is_unread() { ((line.right() - line.left()) as f32) < style.em } else { line.has_new_mark(style) }
}
