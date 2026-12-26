//! Work that takes too long for the desk.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use locutura_platform::{Work, step_back};

use crate::guard::guarded;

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
            in_thread("errand", move || {
                yield_to_game(Work::Background);
                guarded(job);
            });
        })
    }

    /// Does one job after the other, in the order in which they come: for files, so that whoever saves and
    /// then loads gets what was saved.
    pub fn clerk() -> Self {
        let (give, jobs) = crossbeam_channel::unbounded::<Job>();
        in_thread("clerk", move || {
            yield_to_game(Work::Background);
            // One file that brings the clerk down must not keep all others from being saved.
            for job in jobs {
                guarded(job);
            }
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

/// Has something done in a thread of its own. Says whether there is one: the system may have none left.
pub fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) -> bool {
    let started = thread::Builder::new().name(name.to_owned()).spawn(work);
    started.inspect_err(|error| tracing::error!(%error, name, "there is no thread for this")).is_ok()
}

/// Lets this thread give way to the game. If the system refuses, we work on as we are.
pub fn yield_to_game(work: Work) {
    if let Err(error) = step_back(work) {
        tracing::debug!(%error, "a thread keeps its priority");
    }
}
