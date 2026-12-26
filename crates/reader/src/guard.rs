//! What happens if a part of the reader fails in a way that nobody has foreseen.
//!
//! Such a failure ends what was being done and not the thread: it is written to the log, told as a trouble, and
//! the part begins anew. Only if the desk fails, which owns everything, does the reader end; the window starts it
//! again.

use std::panic::{self, AssertUnwindSafe};
use std::thread;

/// Has every failure written to the log: where it happened, and in which thread. What the program says about it
/// is left out, because it may contain the text of the game.
pub fn write_failures_down() {
    panic::set_hook(Box::new(|failure| {
        let place = failure.location().map(ToString::to_string).unwrap_or_default();
        let thread = thread::current().name().unwrap_or("without a name").to_owned();
        tracing::error!(place, thread, "something has failed that must not fail");
    }));
}

/// Does something that may fail. Returns nothing if it has, and then whatever it has worked on should be made
/// anew.
pub fn guarded<T>(what: impl FnOnce() -> T) -> Option<T> {
    panic::catch_unwind(AssertUnwindSafe(what)).ok()
}

/// What people are told about it.
pub fn has_stumbled(who: &str) -> String {
    format!("{who} has stumbled and was started again. If that happens often, locutura.log says where.")
}
