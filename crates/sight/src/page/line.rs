use std::time::Duration;

use locutura_core::{Moment, PixelArea, SeenLine, SeenWord};

use super::turn::Found;
use super::words::{Agreement, Word, words_in};
use crate::SightError;
use crate::ink::{Stretch, Style};
use crate::networks::{Letter, Reading};

/// One line of the page: where its ink stands and what has been read of it.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    pub(super) top: u32,
    pub(super) bottom: u32,
    /// Its ink at the last look. Never empty.
    pub(super) stretches: Vec<Stretch>,
    /// When its ink has changed lately, and from where on, measured from its beginning.
    changes: Vec<(Moment, u32)>,
    /// How long it has been since when.
    growth: Vec<(Moment, u32)>,
    read: Vec<Piece>,
}

/// A part of a line that has been read in one go. Places are measured from the beginning of the line,
/// because a centred line moves to the left with every letter.
#[derive(Debug, Clone)]
struct Piece {
    begin: u32,
    end: u32,
    /// Whether it was read because nothing came after it. Then it may still grow.
    open: bool,
    words: Vec<(Word, Option<Moment>)>,
    agreement: Agreement,
}

/// Longer pieces, in em, are cut where a blank is likely, so that no word has to wait for the end of the
/// line: slanted words can stand so close that no blank is a sure one.
const LONG: f32 = 5.0;

/// Edges tremble by a pixel or two.
const TREMBLING: u32 = 2;

/// So long ink has to stand still before it is read while the game goes on typing.
const SETTLED: Duration = Duration::from_millis(50);

/// How much of a line may be read by now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Until {
    /// All of it: another line follows, or nothing has come for a while.
    End { is_last: bool },
    /// What is followed by a sure blank and more ink.
    LastBlank,
}

impl Line {
    pub(super) fn new(found: &Found<'_>, at: Moment) -> Self {
        let (top, bottom) = (found.top, found.bottom);
        let mut line = Self {
            top,
            bottom,
            stretches: found.stretches.to_vec(),
            changes: vec![(at, 0)],
            growth: Vec::new(),
            read: Vec::new(),
        };
        line.note_growth(at);
        line
    }

    pub(super) fn left(&self) -> u32 {
        self.stretches.first().map_or(0, |stretch| stretch.left)
    }

    pub(super) fn right(&self) -> u32 {
        self.stretches.last().map_or(0, |stretch| stretch.right)
    }

    /// Whether nothing of it has been read.
    pub(super) const fn is_unread(&self) -> bool {
        self.read.is_empty()
    }

    /// Takes over what the last look has found in the same line.
    pub(super) fn see(&mut self, found: &Found<'_>, at: Moment) {
        // A line without tall letters looks lower than it is until the first of them comes.
        let moved = found.top.abs_diff(self.top) > (self.bottom - self.top) / 2;
        (self.top, self.bottom) = if moved {
            (found.top, found.bottom)
        } else {
            (self.top.min(found.top), self.bottom.max(found.bottom))
        };
        self.changes.retain(|(changed, _)| at.since(*changed) < SETTLED);
        if let Some(from) = self.first_change(found.stretches) {
            self.changes.push((at, from));
        }
        self.stretches.clear();
        self.stretches.extend_from_slice(found.stretches);
        self.note_growth(at);
    }

    fn note_growth(&mut self, at: Moment) {
        let length = self.right() - self.left();
        // What has been taken away again, such as a marker, was no part of the text.
        while self.growth.pop_if(|(_, before)| *before > length + TREMBLING).is_some() {}
        if self.growth.last().is_none_or(|(_, before)| length > *before + TREMBLING) {
            self.growth.push((at, length));
        }
    }

    /// When the line first was so long.
    fn since(&self, length: u32) -> Option<Moment> {
        self.growth.iter().find(|(_, grown)| grown + TREMBLING >= length).map(|(at, _)| *at)
    }

    /// Where the ink differs from what it was, measured from the beginning of the line.
    fn first_change(&self, now: &[Stretch]) -> Option<u32> {
        let moved = |one: u32, other: u32| one.abs_diff(other) > TREMBLING;
        let left = now.first()?.left;
        let changed = now.iter().enumerate().find(|(at, now)| {
            self.stretches.get(*at).is_none_or(|before| {
                moved(before.left - self.left(), now.left - left)
                    || moved(before.right - self.left(), now.right - left)
            })
        });
        let all_there =
            || now.last().map(|last| last.right - left).filter(|_| now.len() < self.stretches.len());
        changed.map(|(_, stretch)| stretch.left - left).or_else(all_there)
    }

    /// Whatever has changed lately was not typed. It can be read at once.
    pub(super) fn settle(&mut self) {
        self.changes.clear();
    }

    /// Up to where the ink has stood still long enough to be read.
    fn settled(&self, at: Moment) -> u32 {
        let recent = self.changes.iter().filter(|(changed, _)| at.since(*changed) < SETTLED);
        recent.map(|&(_, from)| from).min().unwrap_or(u32::MAX)
    }

    /// Forgets what has been read, because more of the line can be seen now than before.
    pub(super) fn forget(&mut self) {
        self.read.clear();
    }

    /// What has not been read yet and may be, as ranges of stretches. Each of them ends where a blank
    /// surely is, or where one is likely if it would become too long.
    pub(super) fn unread(&self, style: &Style, until: Until, at: Moment) -> Vec<std::ops::Range<usize>> {
        let begin = self.first_unread(style);
        let mut pieces = self.pieces(begin, style);
        if until == Until::LastBlank
            && let Some(last) = pieces.pop()
        {
            // A script without blanks can be read as soon as there are a few letters.
            let length = self.stretches[last.end - 1].right - self.stretches[last.start].left;
            if style.blankless && length as f32 > LONG * style.em {
                pieces.push(last);
            }
        }
        if until != (Until::End { is_last: true }) {
            // Letters that fade in leave holes that look like blanks, and close again.
            let (settled, left) = (self.settled(at), self.left());
            let stands = |stretch: &Stretch| stretch.right - left <= settled;
            let standing = self.stretches.iter().take_while(|stretch| stands(stretch)).count();
            // In a script without blanks the piece at the end grows with every letter. What stands of it
            // will do.
            if let Some(last) = pieces.last_mut().filter(|_| style.blankless && until == Until::LastBlank) {
                last.end = last.end.min(standing).max(last.start);
            }
            pieces.retain(|piece| !piece.is_empty() && piece.end <= standing);
        }
        pieces
    }

    /// From which stretch on the recogniser should look to read those from `begin` to `end`. An "I" at the
    /// beginning looks like a "1" or a bracket, so it is shown with the word before it.
    fn with_context(&self, begin: usize, end: usize, style: &Style) -> usize {
        /// In em. A letter that is wider can be told from others.
        const NARROW: f32 = 0.5;

        let is_blank = |at: usize| {
            (self.stretches[at].left - self.stretches[at - 1].right) as f32 >= style.surely_blank()
        };
        let word = (begin + 1..end).find(|&at| is_blank(at)).unwrap_or(end);
        let width = (self.stretches[word - 1].right - self.stretches[begin].left) as f32;
        if begin == 0 || style.blankless || width > NARROW * style.em {
            return begin;
        }
        (1..begin).rev().find(|&at| is_blank(at)).unwrap_or(0)
    }

    /// Whether a clause ends with these stretches.
    pub(super) fn ends_clause(&self, piece: &std::ops::Range<usize>) -> bool {
        self.stretches[piece.end - 1].ends_clause
    }

    /// Whether all that is new is one small mark behind a sure blank.
    pub(super) fn has_new_mark(&self, style: &Style) -> bool {
        let left = self.left();
        let end = self.read.last().map_or(0, |last| last.end);
        let is_new =
            |stretch: &&Stretch| (stretch.left - left).saturating_sub(end) as f32 >= style.surely_blank();
        let new: Vec<_> = self.stretches.iter().skip_while(|stretch| !is_new(stretch)).collect();
        let grown = self.stretches.len() - new.len() > 0
            && self.first_unread(style) < self.stretches.len() - new.len();
        match (new.first(), new.last()) {
            (Some(first), Some(last)) => !grown && ((last.right - first.left) as f32) < style.em,
            _ => false,
        }
    }

    /// The first stretch that has not been read, or has grown since.
    fn first_unread(&self, style: &Style) -> usize {
        // Edges tremble. A full stop adds more than this.
        let slack = ((0.15 * style.em) as u32).max(3);
        let Some(last) = self.read.last() else { return 0 };
        let left = self.left();
        let is_behind = |stretch: &Stretch| {
            // What has a blank behind it cannot grow any more.
            let grows = last.open && stretch.right - left > last.end + slack;
            grows || u32::midpoint(stretch.left, stretch.right) - left > last.end
        };
        let Some(behind) = self.stretches.iter().position(is_behind) else { return self.stretches.len() };
        let gap = (self.stretches[behind].left - left).saturating_sub(last.end);
        if last.open && (gap as f32) < style.surely_blank() {
            // More letters have come after it had been read. It is read again as a whole.
            let begin = self.stretches.iter().position(|stretch| stretch.left - left + slack >= last.begin);
            return begin.unwrap_or(behind);
        }
        behind
    }

    fn pieces(&self, begin: usize, style: &Style) -> Vec<std::ops::Range<usize>> {
        let gap = |at: usize| (self.stretches[at].left - self.stretches[at - 1].right) as f32;
        let long = (LONG * style.em) as u32;
        let mut pieces = Vec::new();
        let mut from = begin;
        for at in begin + 1..=self.stretches.len() {
            // Only the first part of a long piece is searched, so that the cut stays where it is while
            // the line grows.
            while !style.blankless && self.stretches[at - 1].right - self.stretches[from].left > long {
                let near = |at: &usize| self.stretches[*at].left - self.stretches[from].left < long;
                let widest =
                    (from + 1..at).take_while(near).max_by(|&one, &other| gap(one).total_cmp(&gap(other)));
                let Some(cut) = widest.filter(|&cut| gap(cut) >= 0.65 * style.surely_blank()) else { break };
                pieces.push(from..cut);
                from = cut;
            }
            if at == self.stretches.len() || gap(at) >= style.surely_blank() {
                pieces.push(from..at);
                from = at;
            }
        }
        pieces
    }

    /// Reads these pieces in one go. Several words at once are read better than each on its own.
    pub(super) fn read(
        &mut self,
        pieces: &[std::ops::Range<usize>],
        until: Until,
        style: &Style,
        mut recognise: impl FnMut(PixelArea) -> Result<Reading, SightError>,
    ) -> Result<(), SightError> {
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else { return Ok(()) };
        let mut range = first.start..last.end;
        let context = self.with_context(range.start, range.end, style);
        let mut reading = recognise(self.area(&(context..range.end), style))?;
        if context < range.start {
            let border =
                u32::midpoint(self.stretches[range.start - 1].right, self.stretches[range.start].left);
            let is_new = |letter: &Letter| letter.column > border as f32 && letter.glyph != ' ';
            let known = reading.letters.iter().position(is_new).unwrap_or(reading.letters.len());
            reading.letters.drain(..known);
        }
        if style.blankless && until == Until::LastBlank {
            range.end = self.keep_whole_letters(&mut reading, range.clone(), style);
        }
        let left = self.left();
        let (begin, end) =
            (self.stretches[range.start].left - left, self.stretches[range.end - 1].right - left);
        // What is read again takes the place of what had been read.
        self.read.retain(|piece| piece.begin < begin);
        let ends_line = range.end == self.stretches.len();
        let open = ends_line && matches!(until, Until::End { is_last: true });
        let (words, agreement) = words_in(&reading, &self.stretches[range], style);
        let words = words.into_iter().map(|word| (self.since(word.right.saturating_sub(left)), word));
        let words = words.map(|(since, word)| (word, since)).collect();
        self.read.push(Piece { begin, end, open, words, agreement });
        Ok(())
    }

    /// Without blanks nobody knows whether the letter at the end is complete, and gaps are inside of
    /// letters as well. So the last ones are not believed, and the cut is made where the recogniser says
    /// that one letter ends and the next one begins. Returns the first stretch behind it.
    fn keep_whole_letters(
        &self,
        reading: &mut Reading,
        range: std::ops::Range<usize>,
        style: &Style,
    ) -> usize {
        let doubtful = self.stretches[range.end - 1].right as f32 - 1.2 * style.em;
        let kept = reading.letters.iter().take_while(|letter| letter.column < doubtful).count();
        let (Some(last), Some(next)) = (reading.letters[..kept].last(), reading.letters.get(kept)) else {
            return range.end;
        };
        let border = f32::midpoint(last.column, next.column);
        reading.letters.truncate(kept);
        let behind = self.stretches[range.clone()]
            .iter()
            .position(|stretch| f32::midpoint(stretch.left as f32, stretch.right as f32) > border);
        behind.map_or(range.end, |behind| range.start + behind.max(1))
    }

    /// The part of the picture around some stretches. It ends in the middle of the gaps on both sides, so
    /// that no letter of a neighbour gets in.
    fn area(&self, range: &std::ops::Range<usize>, style: &Style) -> PixelArea {
        /// The air around the ink that the recogniser likes best, in em.
        const BESIDE: f32 = 0.18;
        const ABOVE: f32 = 0.1;

        let (beside, above) = ((BESIDE * style.em) as u32, (ABOVE * style.em) as u32);
        let (first, last) = (self.stretches[range.start], self.stretches[range.end - 1]);
        let mut left = first.left.saturating_sub(beside);
        let mut right = last.right + beside;
        if let Some(before) = range.start.checked_sub(1).map(|before| self.stretches[before]) {
            left = left.max(u32::midpoint(before.right, first.left));
        }
        if let Some(behind) = self.stretches.get(range.end) {
            right = right.min(u32::midpoint(last.right, behind.left));
        }
        let top = self.top.saturating_sub(above);
        PixelArea { left, top, width: (right - left).max(1), height: (self.bottom + above - top).max(1) }
    }

    /// How sure the recogniser was of all of it together: the sum over its letters, and their number.
    pub(super) fn confidence(&self) -> (f32, usize) {
        let words = self.read.iter().flat_map(|piece| &piece.words);
        words.fold((0.0, 0), |(sum, count), (word, _)| {
            let letters = word.text.chars().count();
            (word.confidence.mul_add(letters as f32, sum), count + letters)
        })
    }

    /// How far ink and recogniser agree about the blanks.
    pub(super) fn agreement(&self) -> Agreement {
        self.read.iter().fold(Agreement::default(), |mut all, piece| {
            all.add(piece.agreement);
            all
        })
    }

    /// The words that have been read. The last one of the page may not have all its letters yet.
    pub(super) fn seen(&self, is_last: bool) -> SeenLine {
        let mut words: Vec<SeenWord> = Vec::new();
        for piece in &self.read {
            for (at, (word, since)) in piece.words.iter().enumerate() {
                let confidence = word.confidence;
                match words.last_mut() {
                    // In a script without blanks the next piece goes on with the same word.
                    Some(before) if at == 0 && !before.whole => {
                        before.text.push_str(&word.text);
                        before.confidence = before.confidence.min(confidence);
                        (before.whole, before.since) = (word.ends, before.since.max(*since));
                    }
                    _ => words.push(SeenWord {
                        text: word.text.clone(),
                        confidence,
                        whole: word.ends,
                        since: *since,
                    }),
                }
            }
        }
        if let Some(last) = words.last_mut() {
            let open = is_last && self.read.last().is_some_and(|piece| piece.open);
            last.whole = if is_last { last.whole && !open } else { true };
        }
        SeenLine { words }
    }
}
