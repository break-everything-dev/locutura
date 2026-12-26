//! The connection to the reader.
//!
//! Two threads, and both sleep: one until there is something to send, the other until something comes in.
//! What comes in is told to a function that the owner brings along. The window's thread never waits.

use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use interprocess::local_socket::Stream;
use locutura_protocol::{Letter, Reply, knock};
use serde::Deserialize;

/// How long a reader may take to start before we give up on it.
const PATIENCE: Duration = Duration::from_secs(15);
/// How often we knock while it is starting.
const KNOCK: Duration = Duration::from_millis(60);

/// What has happened on the line.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Somebody is there and listens.
    Connected,
    /// The reader has said something.
    Said(Reply),
    /// The line is dead. It was alive before.
    Lost,
    /// Nobody is there and nobody could be started. The sentence says why.
    Unreachable(String),
}

/// Sends letters to the reader and connects when told to.
#[derive(Debug, Clone)]
pub struct Client {
    orders: Sender<Order>,
}

#[derive(Debug)]
enum Order {
    Connect,
    Send(Letter),
}

impl Client {
    /// A client that is not connected yet.
    ///
    /// `start` starts the reader if nobody answers at `address`; `tell` hears what happens, on another
    /// thread.
    pub fn new(
        address: PathBuf,
        start: impl Fn() -> Result<(), String> + Send + 'static,
        tell: impl Fn(Event) + Clone + Send + 'static,
    ) -> Self {
        let (orders, waiting) = mpsc::channel();
        thread::spawn(move || deliver(&address, &start, &tell, &waiting));
        Self { orders }
    }

    /// Looks for the reader, and starts it if it is not there.
    pub fn connect(&self) {
        self.order(Order::Connect);
    }

    /// Sends a letter. Without a connection it is lost, and `Event::Lost` has said so.
    pub fn send(&self, letter: Letter) {
        self.order(Order::Send(letter));
    }

    fn order(&self, order: Order) {
        // The other end only goes away together with the program.
        let _ = self.orders.send(order);
    }
}

fn deliver(
    address: &Path,
    start: &impl Fn() -> Result<(), String>,
    tell: &(impl Fn(Event) + Clone + Send + 'static),
    waiting: &Receiver<Order>,
) {
    // Whoever listens owns the line, so that nothing is left of it when the reader has gone.
    let mut line: Weak<Stream> = Weak::new();
    for order in waiting {
        match order {
            Order::Connect => match reach(address, start) {
                Ok(stream) => {
                    let stream = Arc::new(stream);
                    tell(Event::Connected);
                    line = Arc::downgrade(&stream);
                    let tell = tell.clone();
                    thread::spawn(move || {
                        listen(&stream, &tell);
                        drop(stream);
                        tell(Event::Lost);
                    });
                }
                Err(why) => tell(Event::Unreachable(why)),
            },
            // If this fails, the thread that listens notices as well and says so.
            Order::Send(letter) => {
                if let Some(stream) = line.upgrade() {
                    let _ = post(&stream, &letter);
                }
            }
        }
    }
}

fn reach(address: &Path, start: &impl Fn() -> Result<(), String>) -> Result<Stream, String> {
    match knock(address) {
        Ok(stream) => return Ok(stream),
        // Another reader would find no better place.
        Err(why) if why.kind() == io::ErrorKind::PermissionDenied => return Err(why.to_string()),
        Err(_) => {}
    }
    start()?;
    let begun = Instant::now();
    loop {
        match knock(address) {
            Ok(stream) => return Ok(stream),
            Err(why) if begun.elapsed() > PATIENCE => {
                return Err(format!(
                    "The reader was started but does not answer. Try again, or start “locutura service” in a \
                     terminal to see what it says. ({why})"
                ));
            }
            Err(_) => thread::sleep(KNOCK),
        }
    }
}

fn post(mut stream: &Stream, letter: &Letter) -> io::Result<()> {
    let mut line = serde_json::to_vec(letter)?;
    line.push(b'\n');
    stream.write_all(&line)
}

fn listen(stream: &Stream, tell: &impl Fn(Event)) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if let Some(reply) = understand(&line) {
            tell(Event::Said(reply));
        }
    }
}

/// A line that we do not know comes from a reader that is newer than we are. If it is an answer, somebody
/// is waiting for it and has to be told; news can be passed over.
fn understand(line: &str) -> Option<Reply> {
    #[derive(Deserialize)]
    struct Answered {
        id: u64,
    }
    serde_json::from_str(line).ok().or_else(|| {
        let Answered { id } = serde_json::from_str(line).ok()?;
        let failed =
            "The reader gave an answer that this window does not understand. One of the two is older: \
                      quit Locutura and start it again."
                .to_owned();
        Some(Reply::Failed { id, failed })
    })
}

#[cfg(test)]
mod tests {
    use locutura_protocol::News;

    use super::*;

    #[test]
    fn whoever_waits_for_an_answer_we_do_not_know_is_told() {
        let answer = understand(r#"{"id": 3, "ok": {"is": "something_new"}}"#);
        assert!(matches!(answer, Some(Reply::Failed { id: 3, .. })), "{answer:?}");
        assert_eq!(understand(r#"{"news": {"is": "something_new"}}"#), None);
        assert_eq!(understand("nonsense"), None);
    }

    #[test]
    fn news_are_understood() {
        let news = understand(r#"{"news": {"is": "toggle_panel"}}"#);
        assert_eq!(news, Some(Reply::News { news: Box::new(News::TogglePanel) }));
    }
}
