//! What is still worth saying, how fast, and when it is time to go on.
//!
//! | File | Rule |
//! |---|---|
//! | `mod` | what happens when a passage goes, when the player interrupts, when to press "next" |
//! | `passage` | which lines are said in one go, and from where a passage is repeated |
//! | `catching_up` | how the pace follows what is late |

mod catching_up;
mod passage;

use std::collections::VecDeque;
use std::ops::Range;
use std::time::Duration;

use self::catching_up::CatchingUp;
use self::passage::Passage;
use crate::text::space_between;
use crate::{Happening, Kind, Moment, OnNext, PACES, PassageId, Reading, Utterance};

/// The next line is ordered when what has been ordered lasts for no longer than this. It has to be
/// enough for an engine to make the first sound, and is not more, because until then the sentence may
/// still grow, and because what the player clicks away has been computed for nothing.
const AHEAD: Duration = Duration::from_millis(1500);
/// Later than this, nobody knows any more what a line belongs to. Whole passages are then left out...
const TOO_LATE: Duration = Duration::from_secs(10);
/// ...until no more than this is waiting: one larger gap disturbs less than one after every line.
const LATE_ENOUGH: Duration = Duration::from_secs(4);

/// The number of an order to say something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(pub u64);

/// What is to be done.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Say this after everything that was ordered before.
    Say {
        /// For reports about it.
        ticket: Ticket,
        /// What to say.
        utterance: Utterance,
    },
    /// Fade it out if it is being heard, and forget it if not.
    Cut {
        /// The order that no longer counts.
        ticket: Ticket,
    },
    /// Go on at this pace.
    Pace {
        /// What the player has set, times what catching up adds.
        pace: f32,
    },
    /// Press "next" in the game.
    Press {
        /// The passage that is over.
        passage: PassageId,
    },
    /// The game was too fast: this passage has not been said and never will be.
    LeftOut {
        /// The passage.
        passage: PassageId,
    },
}

/// Decides what is said and when.
///
/// It is told what happens to the text, what there is to say, how far the sound is and what the player
/// wants, and answers with [`Order`]s. Ask for them after every report, about twenty times a second while
/// somebody speaks, and at the moment that [`Self::due`] names.
#[derive(Debug)]
pub struct Pacing {
    reading: Reading,
    pace: f32,
    catching_up: CatchingUp,
    /// The oldest first. The last one that had anything to say stays, so that it can be repeated.
    passages: VecDeque<Passage>,
    /// What has been ordered and not yet been said.
    ordered: VecDeque<Ordered>,
    tickets: u64,
    paused: bool,
    orders: Vec<Order>,
    now: Moment,
    /// Since when nobody speaks and nothing waits.
    silent_since: Option<Moment>,
}

#[derive(Debug)]
struct Ordered {
    ticket: Ticket,
    passage: PassageId,
    lines: Range<usize>,
    length: Duration,
    heard: Duration,
}

impl Pacing {
    /// With these settings and the pace that the player has set.
    pub fn new(reading: Reading, pace: f32) -> Self {
        let pace = possible(pace);
        Self {
            reading,
            pace,
            catching_up: CatchingUp::new(pace),
            passages: VecDeque::new(),
            ordered: VecDeque::new(),
            tickets: 0,
            paused: false,
            orders: Vec::new(),
            now: Moment::default(),
            silent_since: None,
        }
    }

    /// Other settings. They count for what comes from now on.
    pub fn set_reading(&mut self, reading: Reading) {
        self.reading = reading;
    }

    /// Another pace. It counts at once.
    pub fn set_pace(&mut self, pace: f32) {
        self.pace = possible(pace);
    }

    /// The pace that is heard.
    pub const fn pace(&self) -> f32 {
        self.pace * self.catching_up.factor()
    }

    /// Whether nobody speaks and nothing waits to be said.
    pub fn is_silent(&self) -> bool {
        self.ordered.is_empty() && self.passages.iter().all(|passage| passage.waiting().is_empty())
    }

    /// Whether the player has heard this text to its end, or wanted to hear no more of it. What was said
    /// beside it, such as words on the picture, does not matter.
    pub fn has_said(&self, id: PassageId) -> bool {
        let Some(passage) = self.passages.iter().find(|passage| passage.id == id) else { return false };
        let is_text = |line: &passage::Line| {
            matches!(line.utterance.kind, Kind::Narration | Kind::Dialogue | Kind::Thought)
        };
        let being_said = self.ordered.iter().filter(|ordered| ordered.passage == id);
        let mut to_come = being_said.flat_map(|ordered| &passage.lines[ordered.lines.clone()]);
        passage.finished && !passage.waiting().iter().any(is_text) && !to_come.any(is_text)
    }

    /// Something has happened to the text. To be told before the utterances that came of it.
    pub fn happened(&mut self, happening: &Happening) {
        match happening {
            Happening::Began { passage, .. } => {
                self.passage(*passage);
            }
            Happening::Clause { passage, .. } => self.passage(*passage).goes_on(),
            Happening::Finished { passage } => self.passage(*passage).finished = true,
            Happening::Gone { passage } => self.leave(*passage),
        }
    }

    /// There is something to say.
    pub fn add(&mut self, utterance: Utterance) {
        let wanted = match utterance.kind {
            Kind::Narration => self.reading.narration,
            Kind::Choice => self.reading.choices,
            _ => true,
        };
        self.passage(utterance.passage).add(utterance, wanted);
    }

    /// The sound of an order is known to be this long, at the pace 1.
    pub fn lasts(&mut self, ticket: Ticket, length: Duration) {
        if let Some(ordered) = self.ordered.iter_mut().find(|ordered| ordered.ticket == ticket) {
            ordered.length = length;
        }
    }

    /// The player has heard this much of an order, measured in its sound at the pace 1.
    pub fn heard(&mut self, ticket: Ticket, so_far: Duration) {
        if let Some(ordered) = self.ordered.iter_mut().find(|ordered| ordered.ticket == ticket) {
            ordered.heard = so_far;
        }
    }

    /// An order has been said to its end, or could not be said at all.
    pub fn said(&mut self, ticket: Ticket) {
        self.ordered.retain(|ordered| ordered.ticket != ticket);
    }

    /// Nothing more is ordered. The caller halts the sound where it is.
    pub const fn pause(&mut self) {
        self.paused = true;
    }

    /// Goes on, from the place where the sound was halted if that text is still there.
    pub const fn resume(&mut self) {
        self.paused = false;
    }

    /// Leaves out the rest of the line that is being said, also what the game has yet to type of it.
    pub fn skip(&mut self) {
        let speaking = self.ordered.front().map(|ordered| ordered.passage);
        let waiting =
            || self.passages.iter().find(|passage| !passage.waiting().is_empty()).map(|passage| passage.id);
        if let Some(id) = speaking.or_else(waiting) {
            self.cut(|ordered| ordered.passage == id);
            let passage = self.passage(id);
            passage.end = Some(passage.next);
        }
    }

    /// Says the last line again from its beginning: the one that is being said, or was said last.
    pub fn repeat(&mut self) {
        let speaking = self.ordered.front().map(|ordered| (ordered.passage, ordered.lines.start));
        let last = || {
            let said =
                self.passages.iter().rev().find(|passage| passage.next > 0 && !passage.lines.is_empty());
            said.map(|passage| (passage.id, passage.next - 1))
        };
        let Some((id, line)) = speaking.or_else(last) else { return };
        for ordered in &self.ordered {
            // What has been prepared after it is said after it, as before.
            if let Some(passage) = self.passages.iter_mut().find(|passage| passage.id == ordered.passage) {
                passage.next = passage.next.min(ordered.lines.start);
            }
        }
        self.cut(|_| true);
        self.passage(id).go_back(line);
    }

    /// What is to be done now.
    pub fn orders(&mut self, now: Moment) -> Vec<Order> {
        let passed = now.since(self.now);
        self.now = self.now.max(now);
        self.leave_out_what_is_too_late();
        self.order_speech();
        if self.ordered.is_empty() {
            self.catching_up.rest();
        } else if !self.paused {
            self.catching_up.follow(self.late(), passed, self.fastest() / self.pace);
        }
        self.orders.extend(self.catching_up.order(self.pace).map(|pace| Order::Pace { pace }));
        self.press();
        self.forget();
        std::mem::take(&mut self.orders)
    }

    /// When to ask for orders even if nothing is reported until then.
    pub fn due(&self) -> Option<Moment> {
        self.leave_at(self.passage_to_leave()?)
    }

    fn passage(&mut self, id: PassageId) -> &mut Passage {
        let at = self.passages.iter().rposition(|passage| passage.id == id).unwrap_or_else(|| {
            self.passages.push_back(Passage::new(id));
            self.passages.len() - 1
        });
        &mut self.passages[at]
    }

    /// The text has disappeared. What becomes of it is for the player to decide.
    fn leave(&mut self, gone: PassageId) {
        for passage in self.passages.iter_mut().filter(|passage| passage.id <= gone) {
            passage.gone = true;
        }
        let keep = match self.reading.on_next {
            // Who has asked for quiet does not want to hear later what they have missed.
            _ if self.paused => None,
            OnNext::Stop => None,
            OnNext::FinishSentence => self.sentence_being_said(gone),
            OnNext::FinishAll => return,
        };
        let is_kept = |id: PassageId, line: usize| keep.is_some_and(|(kept, end)| kept == id && line < end);
        self.cut(|ordered| ordered.passage <= gone && !is_kept(ordered.passage, ordered.lines.start));
        for passage in self.passages.iter_mut().filter(|passage| passage.id <= gone) {
            let end = keep.filter(|(kept, _)| *kept == passage.id).map_or(passage.next, |(_, end)| end);
            passage.end = Some(end);
        }
    }

    /// The passage and the line at which the sentence ends that the player is hearing.
    fn sentence_being_said(&self, gone: PassageId) -> Option<(PassageId, usize)> {
        let speaking = self.ordered.front().filter(|it| it.passage <= gone && !it.heard.is_zero())?;
        let passage = self.passages.iter().find(|passage| passage.id == speaking.passage)?;
        Some((passage.id, passage.sentence_end(speaking.lines.start)))
    }

    fn cut(&mut self, concerns: impl Fn(&Ordered) -> bool) {
        let orders = &mut self.orders;
        self.ordered.retain(|ordered| {
            let cut = concerns(ordered);
            if cut {
                orders.push(Order::Cut { ticket: ordered.ticket });
            }
            !cut
        });
    }

    fn order_speech(&mut self) {
        while !self.paused && self.left_of_ordered().div_f32(self.pace()) < AHEAD {
            let somebody_speaks = !self.ordered.is_empty();
            let Some(passage) = self.passages.iter_mut().find(|passage| !passage.waiting().is_empty()) else {
                return;
            };
            let count = passage.together(somebody_speaks);
            let lines = passage.next..passage.next + count;
            passage.next = lines.end;
            let pieces = &passage.lines[lines.clone()];
            let text = pieces.iter().fold(String::new(), |mut text, line| {
                if !text.is_empty() && space_between(&text, &line.utterance.text) {
                    text.push(' ');
                }
                text + &line.utterance.text
            });
            let utterance = Utterance { text, ..pieces[count - 1].utterance.clone() };
            let length = pieces.iter().map(|line| line.length).sum();
            self.tickets += 1;
            let ticket = Ticket(self.tickets);
            self.ordered.push_back(Ordered {
                ticket,
                passage: passage.id,
                lines,
                length,
                heard: Duration::ZERO,
            });
            self.orders.push(Order::Say { ticket, utterance });
        }
    }

    /// How long what has been ordered still lasts, at the pace 1.
    fn left_of_ordered(&self) -> Duration {
        self.ordered.iter().map(Ordered::left).sum()
    }

    /// How much there is to be said of passages that are no longer on the screen, at the pace 1.
    fn late(&self) -> Duration {
        let is_late = |id: PassageId| self.passages.iter().any(|it| it.id == id && it.gone && !it.again);
        let ordered: Duration = self.ordered.iter().filter(|it| is_late(it.passage)).map(Ordered::left).sum();
        let late = self.passages.iter().filter(|passage| passage.gone && !passage.again);
        ordered + late.flat_map(Passage::waiting).map(|line| line.length).sum::<Duration>()
    }

    /// The highest pace that catching up may reach.
    fn fastest(&self) -> f32 {
        if self.reading.catch_up { possible(self.reading.fastest).max(self.pace) } else { self.pace }
    }

    fn leave_out_what_is_too_late(&mut self) {
        let fastest = self.fastest();
        if self.late().div_f32(fastest) <= TOO_LATE {
            return;
        }
        let newest =
            self.passages.iter().rfind(|passage| !passage.lines.is_empty()).map(|passage| passage.id);
        while self.late().div_f32(fastest) > LATE_ENOUGH {
            let untouched = |passage: &&mut Passage| {
                let begun = passage.next > 0 || passage.waiting().is_empty();
                passage.gone && !passage.again && !begun && Some(passage.id) != newest
            };
            let Some(oldest) = self.passages.iter_mut().find(untouched) else { return };
            oldest.end = Some(0);
            self.orders.push(Order::LeftOut { passage: oldest.id });
        }
    }

    /// The passage that could be left by pressing "next": complete, said, and nothing for the player to do.
    fn passage_to_leave(&self) -> Option<PassageId> {
        let passage = self.passages.back()?;
        let over = passage.finished && !passage.gone && !passage.pressed && !passage.needs_player;
        (self.reading.press_next && !self.paused && over && self.is_silent()).then_some(passage.id)
    }

    /// When the pause before "next" is over. It begins when the voice has finished, or when the passage is
    /// complete if there was nothing to say: people want to see "..." as well.
    fn leave_at(&self, id: PassageId) -> Option<Moment> {
        let silent = self.silent_since?;
        let passage = self.passages.iter().find(|passage| passage.id == id)?;
        let since = passage.over_since.filter(|_| passage.is_mute()).map_or(silent, |over| over.max(silent));
        Some(since + Duration::from_millis(self.reading.press_next_after.into()))
    }

    fn press(&mut self) {
        if !self.is_silent() {
            self.silent_since = None;
            return;
        }
        self.silent_since.get_or_insert(self.now);
        let Some(id) = self.passage_to_leave() else { return };
        let now = self.now;
        self.passage(id).over_since.get_or_insert(now);
        if self.leave_at(id).is_some_and(|at| self.now >= at) {
            self.passage(id).pressed = true;
            self.orders.push(Order::Press { passage: id });
        }
    }

    /// Keeps nothing but what is on the screen, what is still to be said and what could be repeated.
    fn forget(&mut self) {
        let said_last = self.passages.iter().rfind(|passage| passage.next > 0).map(|passage| passage.id);
        let ordered = &self.ordered;
        self.passages.retain(|passage| {
            let speaking = ordered.iter().any(|ordered| ordered.passage == passage.id);
            !passage.gone || speaking || !passage.waiting().is_empty() || Some(passage.id) == said_last
        });
    }
}

/// Settings are read from a file that anybody can write, and the rules divide by the pace.
fn possible(pace: f32) -> f32 {
    if pace.is_finite() { pace.clamp(*PACES.start(), *PACES.end()) } else { 1.0 }
}

impl Ordered {
    fn left(&self) -> Duration {
        self.length.saturating_sub(self.heard)
    }
}

impl Utterance {
    /// About how long it takes to say this at the pace 1, before any engine has tried: fifteen letters a
    /// second, and the pauses that marks ask for.
    pub fn estimated_length(&self) -> Duration {
        let pauses = self.text.chars().map(|c| match c {
            ',' | ';' | ':' | '—' => 150,
            '.' | '!' | '?' | '…' => 300,
            _ => 0,
        });
        Duration::from_millis(self.text.chars().count() as u64 * 1000 / 15 + pauses.sum::<u64>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_impossible_pace_does_no_harm() {
        for pace in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let mut pacing = Pacing::new(Reading { fastest: pace, ..Reading::default() }, pace);
            pacing.set_pace(pace);
            pacing.orders(Moment::from_millis(20));
            assert!(PACES.contains(&pacing.pace()), "{pace}");
        }
    }

    #[test]
    fn an_evening_of_unread_lines_leaves_nothing_behind() {
        let mut pacing = Pacing::new(Reading::default(), 1.0);
        for id in 1..=1000 {
            let passage = PassageId(id);
            pacing.happened(&Happening::Began { passage, name: None });
            pacing.happened(&Happening::Finished { passage });
            pacing.happened(&Happening::Gone { passage });
            pacing.orders(Moment::from_millis(id * 1000));
        }
        assert_eq!(pacing.passages.len(), 0);
    }
}
