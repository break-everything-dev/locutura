//! One window for each home: whoever starts a second one means the first.

use std::io::{self, BufRead as _, BufReader, Read as _};
use std::thread;

use interprocess::local_socket::traits::ListenerExt as _;
use locutura_protocol::{asks_to_leave, knock, open, window_address};

/// Why somebody has called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// They have started a second window, so they want to see the first.
    Come,
    /// Locutura is being removed.
    Leave,
}

/// Longer than anything that is said at this door.
const LONGEST: u64 = 64;

/// Brings the window that is already there to the front, and says whether there is one.
pub fn call_the_first() -> bool {
    knock(&window_address()).is_ok()
}

/// Calls the function whenever somebody calls. The thread sleeps in between.
pub fn wait_for_others(called: impl Fn(Call) + Send + 'static) -> io::Result<()> {
    // Nobody has answered there, so what is left lying about belongs to a window that has crashed.
    let door = open(&window_address())?;
    thread::spawn(move || {
        for caller in door.incoming().flatten() {
            // Whoever starts a second window hangs up without a word.
            let mut said = String::new();
            let _ = BufReader::new(caller).take(LONGEST).read_line(&mut said);
            called(if asks_to_leave(&said) { Call::Leave } else { Call::Come });
        }
    });
    Ok(())
}
