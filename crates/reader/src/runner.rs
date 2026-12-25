//! Work that takes too long for the desk.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use locutura_platform::{Work, step_back};

/// A piece of work. It sends its result to whoever wants it.
pub type Job = Box<dyn FnOnce() + Send>;

/// Somebody who does jobs, somewhere else.
#[derive(Clone)]
pub struct Runner {
    give: Arc<dyn Fn(Job) + Send + Sync>,
}

impl Runner {
    /// Does every job on a thread of its own: for questions to the internet, which may take minutes and
    /// must not wait for each other.
    pub fn errands() -> Self {
        Self::new(|job| {
            let work = move || {
                yield_to_game(Work::Background);
                job();
            };
            if let Err(error) = thread::Builder::new().name("errand".into()).spawn(work) {
                tracing::error!(%error, "no thread for an errand");
            }
        })
    }

    /// Does one job after the other, in the order in which they come: for files, so that whoever saves and
    /// then loads gets what was saved.
    pub fn clerk() -> Self {
        let (give, jobs) = crossbeam_channel::unbounded::<Job>();
        thread::spawn(move || {
            yield_to_game(Work::Background);
            jobs.iter().for_each(|job| job());
        });
        Self::new(move |job| {
            // The clerk only goes when nobody can give jobs any more.
            let _ = give.send(job);
        })
    }

    /// Does every job at once, while the caller waits. For tests, whose clock stands still meanwhile.
    pub fn at_once() -> Self {
        Self::new(|job| job())
    }

    /// Has a job done.
    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        (self.give)(Box::new(job));
    }

    /// Waits until everything that was given to a clerk before this moment is done, but not for ever.
    pub fn finish(&self, longest: Duration) {
        let (done, waiting) = crossbeam_channel::bounded(1);
        self.run(move || {
            let _ = done.send(());
        });
        let _ = waiting.recv_timeout(longest);
    }

    fn new(give: impl Fn(Job) + Send + Sync + 'static) -> Self {
        Self { give: Arc::new(give) }
    }
}

/// Lets this thread give way to the game. If the system refuses, we work on as we are.
pub fn yield_to_game(work: Work) {
    if let Err(error) = step_back(work) {
        tracing::debug!(%error, "a thread keeps its priority");
    }
}
