//! What there is to say about one passage, and how much of it has been said.

use std::time::Duration;

use crate::{Kind, Moment, PassageId, Utterance};

/// Pieces of one sentence are said in one go up to this number of letters.
const LONGEST: usize = 220;

#[derive(Debug)]
pub(super) struct Line {
    pub(super) utterance: Utterance,
    /// At the pace 1.
    pub(super) length: Duration,
}

#[derive(Debug)]
pub(super) struct Passage {
    pub(super) id: PassageId,
    pub(super) lines: Vec<Line>,
    /// The first line that has not been ordered.
    pub(super) next: usize,
    /// Nothing is said from this line on, although it is there.
    pub(super) end: Option<usize>,
    /// The first lines of the pages, in games that add page to page.
    pages: Vec<usize>,
    pub(super) finished: bool,
    pub(super) gone: bool,
    /// The player wants to hear it once more, however late that is.
    pub(super) again: bool,
    /// Whether the player has to do something that no voice has told them about: choose, or read.
    pub(super) needs_player: bool,
    pub(super) pressed: bool,
    /// Since when it could be left, if somebody has asked.
    pub(super) over_since: Option<Moment>,
}

impl Passage {
    pub(super) fn new(id: PassageId) -> Self {
        Self {
            id,
            lines: Vec::new(),
            next: 0,
            end: None,
            pages: vec![0],
            finished: false,
            gone: false,
            again: false,
            needs_player: false,
            pressed: false,
            over_since: None,
        }
    }

    /// The text goes on. If it had been complete, the player or somebody else has turned the page.
    pub(super) fn goes_on(&mut self) {
        if std::mem::replace(&mut self.finished, false) {
            if self.end.take().is_some() {
                self.next = self.lines.len();
            }
            self.pages.push(self.lines.len());
            (self.needs_player, self.pressed, self.over_since) = (false, false, None);
        }
    }

    /// Whether there is nothing to say on the page that is there.
    pub(super) fn is_mute(&self) -> bool {
        self.pages.last() == Some(&self.lines.len())
    }

    /// `wanted` is whether the player wants to hear this kind of text.
    pub(super) fn add(&mut self, utterance: Utterance, wanted: bool) {
        self.needs_player |= !wanted || utterance.kind == Kind::Choice;
        if wanted {
            let length = utterance.estimated_length();
            self.lines.push(Line { utterance, length });
        }
    }

    /// The lines that have still to be ordered.
    pub(super) fn waiting(&self) -> &[Line] {
        let end = self.end.unwrap_or(self.lines.len());
        self.lines.get(self.next..end).unwrap_or_default()
    }

    /// How many of the waiting lines belong together: pieces of one sentence by the same voice sound
    /// better in one go, but only if nobody has to wait for that.
    pub(super) fn together(&self, may_join: bool) -> usize {
        let waiting = self.waiting();
        let Some(first) = waiting.first().map(|line| &line.utterance) else { return 0 };
        let mut letters = first.text.len();
        let joined = waiting.windows(2).take_while(|two| {
            let (before, line) = (&two[0].utterance, &two[1].utterance);
            letters += line.text.len();
            may_join
                && !before.ends_sentence
                && (&line.speaker, line.kind) == (&first.speaker, first.kind)
                && letters <= LONGEST
        });
        1 + joined.count()
    }

    /// The first line that does not belong to the sentence of the line `at`.
    pub(super) fn sentence_end(&self, at: usize) -> usize {
        let rest = self.lines[at..].iter().position(|line| line.utterance.ends_sentence);
        rest.map_or(self.lines.len(), |more| at + more + 1)
    }

    /// Goes back to the beginning of the page on which the line `at` is.
    pub(super) fn go_back(&mut self, at: usize) {
        self.next = self.pages.iter().rev().copied().find(|&page| page <= at).unwrap_or(0);
        (self.end, self.again) = (None, true);
    }
}
