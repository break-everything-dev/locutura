use std::time::Duration;

use locutura_core::Moment;

/// Between the first look and the second one, which confirms it.
const CONFIRM: Duration = Duration::from_millis(300);
/// After that for a few looks, in case something else appears.
const SOON: Duration = Duration::from_secs(1);
/// And later, while the player has gone to make tea.
const LATER: Duration = Duration::from_secs(4);
/// Words count when so many looks have seen them.
const NEEDED: u32 = 2;

/// When it is time to look at the whole picture: only while the text box is at rest, so that the second
/// pass never gets in the way of the first one.
#[derive(Debug, Default)]
pub struct Scenery {
    next: Option<Moment>,
    /// Looks since the box has come to rest.
    looks: u32,
    /// Somebody is looking at this moment.
    busy: bool,
    /// The number of the last picture that was looked at.
    seen: Option<u64>,
}

impl Scenery {
    /// The text in the box is complete, or there is none.
    pub fn box_rests(&mut self, now: Moment) {
        if self.next.is_none() && !self.busy {
            self.next = Some(now);
        }
    }

    /// The game is typing.
    pub fn box_moves(&mut self) {
        (self.next, self.looks) = (None, 0);
    }

    /// When to take the next picture.
    pub const fn due(&self) -> Option<Moment> {
        self.next
    }

    /// A picture is being taken.
    pub const fn begin(&mut self) {
        (self.next, self.busy) = (None, true);
    }

    /// The picture is there. Returns whether it is worth looking at: not if nothing has changed since it
    /// was looked at twice.
    pub fn is_worth_a_look(&mut self, picture: u64) -> bool {
        let known = self.seen.replace(picture) == Some(picture);
        !known || self.looks < NEEDED
    }

    /// The look is over, or there was nothing to look at. `rests` is whether the box still does.
    pub fn done(&mut self, now: Moment, rests: bool) {
        self.busy = false;
        if !rests {
            return self.box_moves();
        }
        self.looks += 1;
        let pause = match self.looks {
            1 => CONFIRM,
            2..=6 => SOON,
            _ => LATER,
        };
        self.next = Some(now + pause);
    }

    /// The look came to nothing. It does not count, so it is tried again a little later.
    pub fn failed(&mut self, now: Moment, rests: bool) {
        (self.busy, self.seen) = (false, None);
        self.next = rests.then_some(now + SOON);
    }

    /// Whether everything that can be seen on the picture has been seen.
    pub const fn is_settled(&self) -> bool {
        self.looks >= NEEDED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(millis: u64) -> Moment {
        Moment::from_millis(millis)
    }

    #[test]
    fn nobody_looks_at_the_picture_while_the_game_types() {
        let mut scenery = Scenery::default();
        assert_eq!(scenery.due(), None);
        scenery.box_rests(at(100));
        assert_eq!(scenery.due(), Some(at(100)));
        scenery.box_moves();
        assert_eq!(scenery.due(), None);
    }

    #[test]
    fn a_picture_that_stays_is_looked_at_twice() {
        let mut scenery = Scenery::default();
        scenery.box_rests(at(0));
        for (now, worth) in [(0, true), (300, true), (1300, false)] {
            assert_eq!(scenery.due(), Some(at(now)));
            scenery.begin();
            assert_eq!(scenery.due(), None, "one at a time");
            assert_eq!(scenery.is_worth_a_look(7), worth, "at {now} ms");
            scenery.done(at(now), true);
        }
        assert!(scenery.is_settled());
        scenery.begin();
        assert!(scenery.is_worth_a_look(8), "something has changed");
    }

    #[test]
    fn a_look_that_is_overtaken_by_the_game_does_not_count() {
        let mut scenery = Scenery::default();
        scenery.box_rests(at(0));
        scenery.begin();
        scenery.box_moves();
        scenery.done(at(50), false);
        assert!(scenery.due().is_none() && !scenery.is_settled());
        scenery.box_rests(at(900));
        assert_eq!(scenery.due(), Some(at(900)));
    }
}
