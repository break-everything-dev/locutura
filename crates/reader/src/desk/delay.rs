use std::collections::VecDeque;
use std::time::Duration;

/// So many are kept. Few, so that the number shows soon if something has changed.
const KEPT: usize = 9;

/// How long the player waits for a voice: from the picture with the last letter of a clause to its first
/// sound.
#[derive(Debug, Default)]
pub struct Delay {
    last: VecDeque<Duration>,
}

impl Delay {
    /// Adds a measurement.
    pub fn note(&mut self, delay: Duration) {
        if self.last.len() == KEPT {
            self.last.pop_front();
        }
        self.last.push_back(delay);
    }

    /// The middle one of the last few, in milliseconds. One outlier does not move it.
    pub fn middle(&self) -> Option<u32> {
        let mut sorted: Vec<Duration> = self.last.iter().copied().collect();
        sorted.sort_unstable();
        sorted.get(sorted.len() / 2).map(|middle| middle.as_millis() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_outlier_does_not_count() {
        let mut delay = Delay::default();
        assert_eq!(delay.middle(), None);
        for millis in [200, 210, 9000, 190, 205] {
            delay.note(Duration::from_millis(millis));
        }
        assert_eq!(delay.middle(), Some(205));
    }

    #[test]
    fn what_was_long_ago_does_not_count() {
        let mut delay = Delay::default();
        (0..KEPT).for_each(|_| delay.note(Duration::from_millis(900)));
        (0..KEPT).for_each(|_| delay.note(Duration::from_millis(100)));
        assert_eq!(delay.middle(), Some(100));
    }
}
