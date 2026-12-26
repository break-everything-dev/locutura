//! The door: where clients come in.
//!
//! Every client has two threads, one that reads its letters and one that writes to it, and both sleep most of
//! the time. The desk only ever puts something into an outbox. A client that does not empty it is given up.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, thread};

use crossbeam_channel::{Receiver, Sender, bounded};
use interprocess::local_socket::traits::{ListenerExt as _, Stream as _};
use interprocess::local_socket::{GenericFilePath, Listener, ListenerOptions, Stream, ToFsName as _};
use locutura_protocol::{Answer, Letter, Request, VERSION};
use serde::Deserialize;

use crate::client::{Client, Outgoing, Question};
use crate::desk::Message;
use crate::runner::in_thread;

/// The longest letter, in bytes. The largest profile has two million.
const LONGEST: u64 = 8 * 1024 * 1024;
/// So many clients at the same time. One window and a few commands are usual; whoever opens more than this has
/// lost count, and each of them costs two threads.
const MOST: usize = 32;
/// How long clients get to hear the last words.
const FAREWELL: Duration = Duration::from_secs(1);

/// Everybody who has come in, and how to know that they have heard everything.
#[derive(Clone, Default)]
pub struct Guests(Arc<Mutex<Inside>>);

#[derive(Default)]
struct Inside {
    guests: Vec<Guest>,
    /// The reader is about to end. Whoever comes now should find nobody, and start another one.
    closed: bool,
    /// Where the door is, and who falls silent when it is gone.
    door: Option<(PathBuf, Receiver<()>)>,
}

/// Somebody who has come in.
struct Guest {
    client: Client,
    /// Hears something when everything has been written to them.
    gone: Receiver<()>,
}

/// Opens the door at that address. Only the current user can come in.
pub fn open(address: &Path) -> io::Result<Listener> {
    if let Some(folder) = address.parent().filter(|_| cfg!(unix)) {
        fs::create_dir_all(folder)?;
    }
    let options = ListenerOptions::new()
        .name(address.to_fs_name::<GenericFilePath>()?)
        // Whatever is there was left by a reader that crashed: a living one holds the lock of the folder.
        .try_overwrite(true);
    for_this_user(options)?.create_sync()
}

#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "on Windows this can fail")]
fn for_this_user(options: ListenerOptions<'_>) -> io::Result<ListenerOptions<'_>> {
    use interprocess::os::unix::local_socket::ListenerOptionsExt as _;
    Ok(options.mode(0o600))
}

#[cfg(windows)]
fn for_this_user(options: ListenerOptions<'_>) -> io::Result<ListenerOptions<'_>> {
    use interprocess::os::windows::{
        local_socket::ListenerOptionsExt as _, security_descriptor::SecurityDescriptor,
    };
    let rights = locutura_platform::only_this_user().map_err(io::Error::other)?;
    let rights = widestring::U16CString::from_str(rights).map_err(io::Error::other)?;
    Ok(options.security_descriptor(SecurityDescriptor::deserialize(&rights)?))
}

impl Guests {
    /// Lets clients in at the door with that address, until [`Guests::say_goodbye`].
    pub fn receive(&self, door: Listener, address: &Path, desk: Sender<Message>) {
        let (leaving, left) = bounded(0);
        self.lock().door = Some((address.to_owned(), left));
        let guests = self.clone();
        in_thread("doorman", move || {
            for stream in door.incoming() {
                match stream {
                    Ok(stream) => {
                        if !guests.let_in(stream, desk.clone()) {
                            break;
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "a client could not come in");
                        // If the system has run out of something, asking again at once does not help.
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            }
            drop(door);
            drop(leaving);
        });
    }

    /// Says whether the door stays open for others.
    fn let_in(&self, stream: Stream, desk: Sender<Message>) -> bool {
        let stream = Arc::new(stream);
        let (client, outbox) = Client::new();
        let (gone_in, gone) = bounded(1);
        {
            let mut inside = self.lock();
            if inside.closed {
                return false;
            }
            let guests = &mut inside.guests;
            guests.retain(|guest| !guest.client.is_lost());
            if guests.len() >= MOST {
                tracing::warn!("there are too many clients, so one more was turned away");
                return true;
            }
            guests.push(Guest { client: client.clone(), gone });
        }
        let (mouth, writing) = (stream.clone(), client.clone());
        let writes = in_thread("to a client", move || {
            write(&mouth, &writing, &outbox);
            let _ = gone_in.send(());
        });
        let reading = client.clone();
        let reads = writes
            && in_thread("from a client", move || {
                read(&stream, &reading, &desk);
                reading.give_up();
                reading.end();
            });
        if !reads {
            client.give_up();
            client.end();
        }
        true
    }

    /// Waits until everybody has heard everything and the door is gone, but not for long. The next reader
    /// needs the address for itself.
    pub fn say_goodbye(&self) {
        let (guests, door) = {
            let mut inside = self.lock();
            inside.closed = true;
            (std::mem::take(&mut inside.guests), inside.door.take())
        };
        for guest in &guests {
            guest.client.end();
        }
        let end = Instant::now() + FAREWELL;
        for guest in guests {
            let _ = guest.gone.recv_deadline(end);
        }
        let Some((address, left)) = door else { return };
        // The doorman sleeps until somebody knocks.
        let knock = address.to_fs_name::<GenericFilePath>().and_then(Stream::connect);
        if knock.is_ok() {
            let _ = left.recv_deadline(end);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Passes on what the client asks for, until it goes or does something that makes no sense.
fn read(stream: &Stream, client: &Client, desk: &Sender<Message>) {
    let mut lines = BufReader::new(stream);
    let mut line = Vec::new();
    let mut knows_us = false;
    while !client.is_lost() {
        line.clear();
        match (&mut lines).take(LONGEST).read_until(b'\n', &mut line) {
            Ok(count) if count > 0 && line.ends_with(b"\n") => {}
            _ => return,
        }
        let letter: Letter = match serde_json::from_slice(&line) {
            Ok(letter) => letter,
            Err(error) => {
                refuse(&line, client, &error);
                continue;
            }
        };
        let question = Question::new(client.clone(), letter.id);
        match letter.ask {
            Request::Hello { version } if version == VERSION => {
                knows_us = true;
                let program = env!("CARGO_PKG_VERSION").to_owned();
                question.answer(Answer::Hello { version: VERSION, program });
            }
            Request::Hello { .. } => {
                question.fail(
                    "This program and the reader that is running are of different versions. Quit Locutura and \
                     start it again.",
                );
                return client.end();
            }
            _ if !knows_us => {
                question.fail("The first letter has to say hello.");
                return client.end();
            }
            request => {
                if desk.send(Message::Asked(question, request)).is_err() {
                    return;
                }
            }
        }
    }
}

/// A letter that cannot be read. If it has a number, somebody is waiting.
fn refuse(line: &[u8], client: &Client, error: &serde_json::Error) {
    #[derive(Deserialize)]
    struct Numbered {
        id: u64,
    }
    tracing::warn!("a letter could not be read");
    if let Ok(Numbered { id }) = serde_json::from_slice(line) {
        Question::new(client.clone(), id)
            .fail(format!("The reader does not understand this request: {error}."));
    }
}

/// Writes whatever is in the outbox, until there is no more or the client does not take it.
fn write(stream: &Stream, client: &Client, outbox: &Receiver<Outgoing>) {
    for outgoing in outbox {
        let Outgoing::Reply(reply) = outgoing else { break };
        let written = serde_json::to_vec(&reply).map_err(io::Error::from).and_then(|mut line| {
            line.push(b'\n');
            (&mut &*stream).write_all(&line)
        });
        if written.is_err() || client.is_lost() {
            break;
        }
    }
    client.give_up();
    hang_up(stream);
}

/// Closes the line for both sides, although the other thread is still listening on it.
#[cfg(unix)]
fn hang_up(stream: &Stream) {
    let Stream::UdSocket(socket) = stream;
    // If it is closed already, all the better.
    let _ = socket.inner().shutdown(std::net::Shutdown::Both);
}

/// Waits until the client has taken everything, and closes the line for both sides. Without that the other
/// thread would go on listening, and the client would wait for ever.
#[cfg(windows)]
fn hang_up(stream: &Stream) {
    use std::os::windows::io::AsHandle as _;
    let Stream::NamedPipe(pipe) = stream;
    // If either fails, the client has gone already.
    let _ = pipe.inner().flush();
    let _ = locutura_platform::hang_up(pipe.as_handle());
}

#[cfg(test)]
mod tests {
    use crossbeam_channel::unbounded;
    use locutura_protocol::{News, Reply};

    use super::*;

    /// An address that nobody else uses.
    fn address(home: &Path) -> PathBuf {
        if cfg!(windows) {
            let name = home.file_name().unwrap().to_string_lossy().into_owned();
            return format!(r"\\.\pipe\locutura-test-{name}").into();
        }
        home.join("reader.sock")
    }

    /// A client that says these lines and hears what comes back.
    struct Caller(BufReader<Stream>);

    impl Caller {
        fn call(address: &Path) -> Self {
            use interprocess::local_socket::traits::Stream as _;
            let name = address.to_fs_name::<GenericFilePath>().unwrap();
            Self(BufReader::new(Stream::connect(name).unwrap()))
        }

        fn say(&mut self, line: &str) {
            self.0.get_mut().write_all(format!("{line}\n").as_bytes()).unwrap();
        }

        fn hear(&mut self) -> Option<Reply> {
            let mut line = String::new();
            self.0.read_line(&mut line).ok().filter(|&count| count > 0)?;
            Some(serde_json::from_str(&line).unwrap())
        }
    }

    fn house() -> (tempfile::TempDir, PathBuf, Guests, Receiver<Message>) {
        let home = tempfile::tempdir().unwrap();
        let address = address(home.path());
        let (desk, messages) = unbounded();
        let guests = Guests::default();
        guests.receive(open(&address).unwrap(), &address, desk);
        (home, address, guests, messages)
    }

    #[test]
    fn whoever_says_hello_may_ask() {
        let (_home, address, _guests, messages) = house();
        let mut caller = Caller::call(&address);
        caller.say(r#"{"id": 1, "ask": {"do": "hello", "version": 1}}"#);
        assert!(matches!(caller.hear(), Some(Reply::Ok { id: 1, .. })));
        caller.say(r#"{"id": 2, "ask": {"do": "pause"}}"#);
        let Ok(Message::Asked(question, Request::Pause)) = messages.recv() else { panic!("no question") };
        question.done();
        assert!(matches!(caller.hear(), Some(Reply::Ok { id: 2, .. })));
        caller.say(r#"{"id": 3, "ask": {"do": "dance"}}"#);
        assert!(matches!(caller.hear(), Some(Reply::Failed { id: 3, .. })));
    }

    #[test]
    fn a_client_of_another_version_is_told_and_leaves() {
        let (_home, address, _guests, _messages) = house();
        for letter in
            [r#"{"id": 1, "ask": {"do": "hello", "version": 99}}"#, r#"{"id": 1, "ask": {"do": "status"}}"#]
        {
            let mut caller = Caller::call(&address);
            caller.say(letter);
            assert!(matches!(caller.hear(), Some(Reply::Failed { id: 1, .. })), "{letter}");
            assert_eq!(caller.hear(), None, "the line is closed");
        }
    }

    #[test]
    fn a_client_that_does_not_listen_holds_nobody_up() {
        let (_home, address, guests, messages) = house();
        let mut caller = Caller::call(&address);
        caller.say(r#"{"id": 1, "ask": {"do": "hello", "version": 1}}"#);
        caller.say(r#"{"id": 2, "ask": {"do": "status"}}"#);
        let Ok(Message::Asked(question, _)) = messages.recv() else { panic!("no question") };
        let client = question.client().clone();
        let begun = Instant::now();
        while !client.is_lost() {
            client.tell(News::Profile { id: "x".repeat(4000) });
            assert!(begun.elapsed() < Duration::from_secs(5), "it is never given up");
        }
        assert!(begun.elapsed() < Duration::from_secs(1));
        guests.say_goodbye();
        assert!(begun.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn the_last_words_are_heard() {
        let (_home, address, guests, messages) = house();
        let mut caller = Caller::call(&address);
        caller.say(r#"{"id": 1, "ask": {"do": "hello", "version": 1}}"#);
        caller.say(r#"{"id": 2, "ask": {"do": "quit"}}"#);
        let Ok(Message::Asked(question, _)) = messages.recv() else { panic!("no question") };
        question.client().tell(News::Bye);
        question.done();
        let listener = thread::spawn(move || std::iter::from_fn(|| caller.hear()).count());
        guests.say_goodbye();
        assert_eq!(listener.join().unwrap(), 3, "hello, goodbye and the answer; then the line is closed");
    }

    #[test]
    #[cfg(unix)]
    fn nobody_else_can_come_in() {
        use std::os::unix::fs::PermissionsExt as _;
        let (_home, address, _guests, _messages) = house();
        assert_eq!(fs::metadata(address).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
