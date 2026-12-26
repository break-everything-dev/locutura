use std::time::Duration;

use locutura_core::Moment;

/// Whether a game is still typing, judged by the ink at the end of the text.
#[derive(Debug, Clone, Default)]
pub(super) struct Pace {
    /// How far the text has come.
    front: Front,
    /// When it last moved.
    moved: Moment,
    /// How many em the game types in a second. Survives the page.
    speed: Option<f32>,
    /// Whether the text ends with a full stop or another mark at the moment.
    has_mark: bool,
    /// How much longer than usual this game stops in the middle of a word.
    stutter: Duration,
}

/// The end of the text: how many lines there are, and how long the last one is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Front {
    pub(super) lines: usize,
    /// In em. Measured from its beginning, because centred lines move while they grow.
    pub(super) length: f32,
}

/// No game that types is slower between two letters of a word than this.
const LONGEST: Duration = Duration::from_millis(400);
/// Shorter pauses happen to every game when it has something else to do.
const SHORTEST: Duration = Duration::from_millis(120);
/// A game that stutters stops in the middle of a word as well. Without a mark at its end a text that is typed
/// gets so much time to go on, because half a word is worse than one that comes a little later. If a word
/// goes on even later than that, the game gets more time from then on, up to the second limit.
const OPEN: Duration = Duration::from_millis(400);
const PATIENT: Duration = Duration::from_millis(1000);
/// After the time that so many letters take, no more are coming.
const LETTERS: f32 = 3.0;
/// The width of a letter, in em.
const LETTER: f32 = 0.5;
/// What comes at once and is longer than this, in em, was not typed.
const AT_ONCE: f32 = 6.0;

impl Pace {
    /// A new page begins. The game will type it as fast as the one before.
    pub(super) fn begin_page(&mut self, at: Moment) {
        (self.front, self.moved) = (Front::default(), at);
    }

    /// Notes whether the text ends with a full stop or another mark.
    pub(super) const fn ends_with_mark(&mut self, has_mark: bool) {
        self.has_mark = has_mark;
    }

    /// Whether the game has been seen to type. One that shows its texts at once does not.
    pub(super) fn is_typing(&self) -> bool {
        self.speed.is_some_and(|speed| speed < f32::MAX)
    }

    /// Notes where the text ends now. Returns whether it has grown.
    pub(super) fn see(&mut self, front: Front, at: Moment) -> bool {
        /// Smaller changes, in em, are trembling edges.
        const TREMBLING: f32 = 0.06;

        let before = self.front;
        let same_line = front.lines == before.lines;
        if !(front.lines > before.lines || (same_line && front.length > before.length + TREMBLING)) {
            return false;
        }
        let stopped = at.since(self.moved);
        if same_line && self.is_typing() && !self.has_mark {
            if stopped > OPEN + self.stutter && stopped < PATIENT * 2 {
                self.stutter = (stopped * 5 / 4).min(PATIENT).saturating_sub(OPEN);
            } else {
                // It is forgotten in the course of some hundred letters.
                self.stutter = self.stutter.mul_f32(0.995);
            }
        }
        let time = stopped.as_secs_f32();
        if before.lines == 0 && (front.lines > 1 || front.length > AT_ONCE) {
            self.speed = Some(self.speed.unwrap_or(f32::MAX));
        } else if same_line && (0.001..0.5).contains(&time) {
            // Pauses at full stops say nothing about the letters.
            let speed = (front.length - before.length) / time;
            self.speed = Some(match self.speed {
                Some(known) if known < f32::MAX => 0.7f32.mul_add(known, 0.3 * speed),
                _ => speed,
            });
        }
        (self.front, self.moved) = (front, at);
        true
    }

    /// The text ends somewhere else than it seemed, but not because it has grown.
    pub(super) fn correct(&mut self, front: Front) {
        self.front = front;
    }

    /// From when on the text counts as complete, unless it grows before.
    pub(super) fn rests_at(&self) -> Moment {
        let wait = self.speed.map_or(LONGEST, |speed| {
            Duration::try_from_secs_f32(LETTERS * LETTER / speed)
                .unwrap_or(LONGEST)
                .clamp(SHORTEST, LONGEST * 2)
        });
        self.moved + if self.is_typing() && !self.has_mark { wait.max(OPEN + self.stutter) } else { wait }
    }

    pub(super) fn rests(&self, at: Moment) -> bool {
        self.front.lines > 0 && at >= self.rests_at()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Moment {
        Moment::from_millis(millis)
    }

    #[test]
    fn a_game_that_stutters_gets_more_time() {
        let mut pace = Pace::default();
        let mut now = 1000;
        for letter in 1..40 {
            // It stops for half a second in the middle of a word.
            now += if letter == 20 { 550 } else { 30 };
            pace.see(Front { lines: 1, length: 0.5 * letter as f32 }, at(now));
        }
        assert!(!pace.rests(at(now + 550)), "it may do so again");
        assert!(pace.rests(at(now + 700)));
        pace.ends_with_mark(true);
        assert!(pace.rests(at(now + 130)), "the end of a sentence stays quick");
    }

    #[test]
    fn a_text_rests_after_the_time_of_three_letters() {
        let mut pace = Pace::default();
        for step in 0..20 {
            // A letter every 60 milliseconds.
            assert!(pace.see(Front { lines: 1, length: 0.5 * (step + 1) as f32 }, at(1000 + 60 * step)));
        }
        let last = 1000 + 60 * 19;
        assert!(!pace.see(Front { lines: 1, length: 10.03 }, at(last + 30)), "that was no letter");
        assert!(!pace.rests(at(last + 150)));
        assert!(!pace.rests(at(last + 390)), "the game may have stopped in the middle of a word");
        assert!(pace.rests(at(last + 410)));
        pace.ends_with_mark(true);
        assert!(pace.rests(at(last + 200)));
    }

    #[test]
    fn a_text_that_is_there_at_once_rests_soon() {
        let mut pace = Pace::default();
        pace.see(Front { lines: 2, length: 9.0 }, at(500));
        assert!(!pace.rests(at(600)));
        assert!(pace.rests(at(620)));
    }

    #[test]
    fn before_the_speed_is_known_there_is_more_patience() {
        let mut pace = Pace::default();
        pace.see(Front { lines: 1, length: 0.5 }, at(0));
        assert!(!pace.rests(at(390)));
        assert!(pace.rests(at(400)));
    }

    #[test]
    fn nothing_rests_where_nothing_is() {
        assert!(!Pace::default().rests(at(5000)));
    }
}
