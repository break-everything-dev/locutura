//! When to doubt what has been learnt about the letters.
//!
//! A style may have been learnt from the title of the game, or the game changes its letters in the middle.
//! Then the box shows text and nothing legible comes of it. As long as that is so, the reader looks again:
//! soon at first, then with growing pauses, but without end. While the picture stays the same, there is
//! nothing new to be found out, so it rests.

use std::time::Duration;

use locutura_core::Moment;

/// So long the detector is not asked again after it has been asked for the first time.
const SHORTEST: Duration = Duration::from_millis(700);
/// The longest pause. A scene without any text costs a look of the detector every so often.
const LONGEST: Duration = Duration::from_secs(10);
/// After a change the picture has come to rest if it stays as it is for so long. A text is complete then.
const QUIET: Duration = Duration::from_millis(300);
/// Looks at the same picture. A second one, because letters may be fading in too slowly to be noticed.
const TRIES: u8 = 2;

/// Whether the box makes sense, and when to look at it again if it does not.
#[derive(Debug, Default)]
pub(super) struct Doubt {
    /// Since when nothing legible has been seen.
    since: Option<Moment>,
    next: Option<Moment>,
    /// When it was looked at last, and how long the pause after that is.
    last: Option<Moment>,
    pause: Duration,
    /// Looks at the picture as it is.
    tries: u8,
    changed: Moment,
}

impl Doubt {
    /// The picture is not the one that it was.
    pub(super) const fn see_change(&mut self, at: Moment) {
        (self.tries, self.changed) = (0, at);
    }

    /// Nothing legible is there yet. Doubts come after a while, unless there are some already.
    pub(super) fn begin(&mut self, at: Moment, patience: Duration) {
        if self.since.is_none() {
            (self.since, self.next) = (Some(at), Some(at + patience));
        }
    }

    /// What was read makes no sense, so there is nothing to wait for.
    pub(super) fn hurry(&mut self, at: Moment) {
        self.since.get_or_insert(at);
        let again = self.last.map_or(at, |last| at.max(last + SHORTEST));
        self.next = Some(self.next.map_or(again, |next| next.min(again)));
    }

    /// Everything is well.
    pub(super) const fn end(&mut self) {
        (self.since, self.next, self.last, self.pause) = (None, None, None, Duration::ZERO);
    }

    /// The box has been looked at. `found` says whether that has shown anything new.
    pub(super) fn note(&mut self, at: Moment, found: bool) {
        self.pause = if found { SHORTEST } else { (self.pause * 2).clamp(SHORTEST, LONGEST) };
        (self.last, self.next) = (Some(at), Some(at + self.pause));
        self.tries += 1;
    }

    /// Waits a little longer without having looked.
    pub(super) fn wait_until(&mut self, next: Moment) {
        self.next = Some(next);
    }

    /// Since when nothing legible has been seen.
    pub(super) const fn since(&self) -> Option<Moment> {
        self.since
    }

    /// How long nothing legible has been seen.
    pub(super) fn lasts(&self, at: Moment) -> Duration {
        self.since.map_or(Duration::ZERO, |since| at.since(since))
    }

    pub(super) fn is_due(&self, at: Moment) -> bool {
        self.due().is_some_and(|due| at >= due)
    }

    /// When to look again. Nothing if only another picture can help.
    pub(super) fn due(&self) -> Option<Moment> {
        let next = self.next.filter(|_| self.tries < TRIES)?;
        // A text that is complete will not get better, so there is no need to wait for the end of a pause.
        let quiet = self.changed + QUIET;
        let rested = self.last.is_none_or(|last| last < self.changed);
        let earliest = self.last.map_or(quiet, |last| quiet.max(last + self.pause / 2));
        Some(if rested && self.last.is_some() { next.min(earliest) } else { next })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Moment {
        Moment::from_millis(millis)
    }

    /// The moments at which the box is looked at if the picture changes all the time.
    fn looks(until: u64) -> Vec<u64> {
        let mut doubt = Doubt::default();
        doubt.begin(at(0), Duration::from_secs(1));
        let mut looks = Vec::new();
        for now in (0..until).step_by(50) {
            doubt.see_change(at(now));
            if doubt.is_due(at(now)) {
                looks.push(now);
                doubt.note(at(now), false);
            }
        }
        looks
    }

    #[test]
    fn it_goes_on_with_growing_pauses_but_without_end() {
        assert_eq!(&looks(20_000)[..5], [1000, 1700, 3100, 5900, 11_500]);
        let last = looks(600_000);
        assert!(*last.last().unwrap() > 580_000);
        assert!(last.len() < 70, "{}", last.len());
    }

    #[test]
    fn the_same_picture_is_not_looked_at_for_ever() {
        let mut doubt = Doubt::default();
        doubt.begin(at(0), Duration::from_secs(1));
        doubt.note(at(1000), false);
        doubt.note(at(1700), false);
        assert_eq!(doubt.due(), None);
        doubt.see_change(at(60_000));
        assert_eq!(doubt.due(), Some(at(3100)), "a new picture may be better");
    }

    #[test]
    fn a_text_that_has_come_to_rest_is_not_kept_waiting() {
        let mut doubt = Doubt::default();
        doubt.begin(at(0), Duration::from_secs(1));
        for now in [1000, 1700, 3100, 5900] {
            doubt.see_change(at(now));
            doubt.note(at(now), false);
        }
        doubt.see_change(at(9000));
        assert_eq!(doubt.due(), Some(at(9300)), "not at 11500");
    }

    #[test]
    fn what_is_read_well_is_not_doubted() {
        let mut doubt = Doubt::default();
        doubt.begin(at(0), Duration::from_secs(1));
        doubt.end();
        assert_eq!(doubt.due(), None);
        doubt.hurry(at(5000));
        assert!(doubt.is_due(at(5000)));
    }
}
