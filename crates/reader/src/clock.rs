use std::time::Instant;

use locutura_core::Moment;

/// Turns the time of the system into [`Moment`]s. All threads have copies of the same one.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    began: Instant,
}

impl Clock {
    /// A clock that begins to count now.
    pub fn start() -> Self {
        Self { began: Instant::now() }
    }

    /// What it shows.
    pub fn now(self) -> Moment {
        Moment(self.began.elapsed())
    }

    /// When it will show that, for functions of the system that wait.
    pub fn instant(self, at: Moment) -> Instant {
        self.began + at.0
    }
}
