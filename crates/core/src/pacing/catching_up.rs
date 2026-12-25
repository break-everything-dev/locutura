//! How much faster to speak while the game is ahead.

use std::time::Duration;

/// How much is added to the pace for every second of speech that is late. More would shorten the wait by
/// little and be heard more often.
const FOR_EACH_SECOND: f32 = 0.20;
/// How quickly the pace may rise and fall, in a second. Slower than this nobody notices; the way back
/// is slower still, because dialogue comes in bursts.
const RISE: f32 = 0.30;
const FALL: f32 = 0.10;
/// Changes smaller than this are not worth an order.
const NOTICEABLE: f32 = 0.02;

/// The pace that is heard: what the player has set, times a factor that follows what is late.
#[derive(Debug)]
pub(super) struct CatchingUp {
    factor: f32,
    /// The pace that was last ordered.
    ordered: f32,
}

impl CatchingUp {
    pub(super) const fn new(pace: f32) -> Self {
        Self { factor: 1.0, ordered: pace }
    }

    pub(super) const fn factor(&self) -> f32 {
        self.factor
    }

    /// Moves the factor for `passed` time in which `late` seconds of speech were waiting.
    pub(super) fn follow(&mut self, late: Duration, passed: Duration, highest: f32) {
        let wanted = (1.0 + late.as_secs_f32() * FOR_EACH_SECOND).min(highest.max(1.0));
        // After a long time without a call the step would be a jump.
        let passed = passed.as_secs_f32().min(0.25);
        self.factor = wanted.clamp(self.factor - FALL * passed, self.factor + RISE * passed);
    }

    /// Nobody speaks, so nobody hears a jump.
    pub(super) const fn rest(&mut self) {
        self.factor = 1.0;
    }

    /// The pace to be ordered, if it has changed enough. What the player sets counts at once.
    pub(super) fn order(&mut self, set: f32) -> Option<f32> {
        let pace = set * self.factor;
        let arrived = (self.factor - 1.0).abs() < f32::EPSILON && (self.ordered - pace).abs() > f32::EPSILON;
        if arrived || (pace - self.ordered).abs() >= NOTICEABLE {
            self.ordered = pace;
            return Some(pace);
        }
        None
    }
}
