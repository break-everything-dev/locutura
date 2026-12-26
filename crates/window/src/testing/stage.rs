//! The pretend reader as a server.

use std::io::{self, BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;
use std::{fs, thread};

use interprocess::local_socket::traits::{ListenerExt as _, Stream as _};
use interprocess::local_socket::{GenericFilePath, ListenerOptions, Stream, ToFsName as _};
use locutura_protocol::{Letter, News, Reply, Request, address, home};

use super::game::{self, Scene};
use super::state::State;

/// A pretend reader that listens where the real one would.
#[derive(Clone)]
pub struct Stage {
    inside: Arc<Inside>,
}

struct Inside {
    state: Mutex<State>,
    /// Everybody who has said `Follow`.
    followers: Mutex<Vec<Arc<Stream>>>,
    /// Everybody.
    clients: Mutex<Vec<Arc<Stream>>>,
    /// What was asked for, in order.
    letters: Mutex<Vec<Request>>,
    /// Lets everybody in, until it is closed.
    doorman: Mutex<Option<JoinHandle<()>>>,
    closed: AtomicBool,
    /// Whether time passes. For tests and photographs it does not.
    lively: AtomicBool,
}

impl Stage {
    /// Opens it. There must not be another reader at the same address.
    pub fn open(scene: Scene) -> io::Result<Self> {
        fs::create_dir_all(home())?;
        let name = address();
        let listener = ListenerOptions::new()
            .name(name.as_path().to_fs_name::<GenericFilePath>()?)
            .try_overwrite(true)
            .create_sync()?;
        let inside = Arc::new(Inside {
            state: Mutex::new(State::new(scene)),
            followers: Mutex::default(),
            clients: Mutex::default(),
            letters: Mutex::default(),
            doorman: Mutex::default(),
            closed: AtomicBool::new(false),
            lively: AtomicBool::new(false),
        });
        let stage = Self { inside };
        let house = stage.clone();
        let doorman = thread::spawn(move || {
            for client in listener.incoming().map_while(Result::ok) {
                if house.inside.closed.load(Ordering::SeqCst) {
                    break;
                }
                let (stage, client) = (house.clone(), Arc::new(client));
                lock(&stage.inside.clients).push(Arc::clone(&client));
                thread::spawn(move || stage.serve(&client));
            }
        });
        *lock(&stage.inside.doorman) = Some(doorman);
        Ok(stage)
    }

    /// Ends it without a word, as a crash would.
    pub fn close(&self) {
        self.inside.closed.store(true, Ordering::SeqCst);
        lock(&self.inside.followers).clear();
        for client in lock(&self.inside.clients).drain(..) {
            hang_up(&client);
        }
        // The doorman sleeps until somebody knocks. He takes the address with him when he goes, so the next
        // reader must not open before that, or it would lose its own.
        let mut doorman = lock(&self.inside.doorman);
        let knock = address().to_fs_name::<GenericFilePath>().and_then(Stream::connect);
        if knock.is_ok()
            && let Some(doorman) = doorman.take()
        {
            let _ = doorman.join();
        }
    }

    /// Tells everybody who follows.
    pub fn tell(&self, news: News) {
        let line = line(&Reply::News { news: Box::new(news) });
        lock(&self.inside.followers).retain(|client| (&**client).write_all(&line).is_ok());
    }

    /// Changes how things are, and tells everybody.
    pub fn change(&self, change: impl FnOnce(&mut State)) {
        let news = {
            let mut state = lock(&self.inside.state);
            change(&mut state);
            state.news()
        };
        self.tell(news);
    }

    /// Everything that was asked for, one JSON object in each line.
    pub fn letters(&self) -> String {
        let letters = lock(&self.inside.letters);
        letters.iter().filter_map(|letter| serde_json::to_string(letter).ok()).collect::<Vec<_>>().join("\n")
    }

    /// Plays the story, over and over, until the stage is closed.
    pub fn play(&self) {
        self.inside.lively.store(true, Ordering::SeqCst);
        for (who, kind, text) in game::LINES.into_iter().cycle() {
            self.say(who, kind, text);
            if self.inside.closed.load(Ordering::SeqCst) {
                return;
            }
        }
    }

    /// Does nothing until it is closed.
    pub fn wait(&self) {
        self.inside.lively.store(true, Ordering::SeqCst);
        while !self.inside.closed.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(200));
        }
    }

    fn say(&self, who: &str, kind: locutura_core::Kind, text: &str) {
        let words: Vec<&str> = text.split(' ').collect();
        let mut from = 0;
        for (number, word) in words.iter().enumerate() {
            let shown = words[..(number + 4).min(words.len())].join(" ");
            self.change(|state| {
                state.status.line = Some(game::line(who, kind, &shown));
                state.status.speaking = true;
            });
            let to = from + word.chars().count();
            self.tell(News::Saying { from, to });
            from = to + 1;
            thread::sleep(Duration::from_millis(120 + 45 * word.len() as u64));
            while lock(&self.inside.state).status.paused {
                thread::sleep(Duration::from_millis(100));
            }
        }
        self.change(|state| state.status.speaking = false);
        thread::sleep(Duration::from_millis(1200));
    }

    /// Pretends to fetch something. With `steps` it takes its time, without it stands still at two fifths.
    pub fn fetch(&self, id: &str, steps: Option<u64>) {
        let total =
            lock(&self.inside.state).downloads.iter().find(|one| one.id == id).map_or(0, |one| one.bytes);
        let tell =
            |done| self.tell(News::Fetching { id: id.to_owned(), done, total, trouble: String::new() });
        let Some(steps) = steps else { return tell(total / 5 * 2) };
        for step in 0..steps {
            tell(total * step / steps);
            thread::sleep(Duration::from_millis(80));
        }
        self.fetched(id);
    }

    /// Something has arrived.
    pub fn fetched(&self, id: &str) {
        let total = {
            let mut state = lock(&self.inside.state);
            state.fetched(id);
            state.downloads.iter().find(|one| one.id == id).map_or(0, |one| one.bytes)
        };
        self.tell(News::Fetching { id: id.to_owned(), done: total, total, trouble: String::new() });
    }

    fn serve(&self, client: &Arc<Stream>) {
        for received in BufReader::new(&**client).lines().map_while(Result::ok) {
            if self.inside.closed.load(Ordering::SeqCst) {
                return;
            }
            let Ok(Letter { id, ask }) = serde_json::from_str::<Letter>(&received) else { continue };
            lock(&self.inside.letters).push(ask.clone());
            if ask == Request::Follow {
                lock(&self.inside.followers).push(Arc::clone(client));
            }
            let fetching = if let Request::Fetch { id } = &ask { Some(id.clone()) } else { None };
            let (answer, news) = lock(&self.inside.state).react(ask);
            let reply = match answer {
                Ok(answer) => Reply::Ok { id, ok: Box::new(answer) },
                Err(failed) => Reply::Failed { id, failed },
            };
            if (&**client).write_all(&line(&reply)).is_err() {
                return;
            }
            for news in news {
                let bye = news == News::Bye;
                self.tell(news);
                if bye {
                    return self.close();
                }
            }
            if let Some(id) = fetching {
                let (stage, lively) = (self.clone(), self.inside.lively.load(Ordering::SeqCst));
                thread::spawn(move || stage.fetch(&id, lively.then_some(60)));
            }
        }
    }
}

/// Closes the line for both sides, although another thread is still listening on it.
#[cfg(unix)]
fn hang_up(client: &Stream) {
    let Stream::UdSocket(socket) = client;
    // If it is closed already, all the better.
    let _ = socket.inner().shutdown(std::net::Shutdown::Both);
}

/// The same for a pipe, whose name Windows does not give away again before everybody has let go of it.
#[cfg(windows)]
fn hang_up(client: &Stream) {
    use std::os::windows::io::AsHandle as _;
    let Stream::NamedPipe(pipe) = client;
    // If either fails, the client has gone already. The first waits until it has taken what was said last.
    let _ = pipe.inner().flush();
    let _ = locutura_platform::hang_up(pipe.as_handle());
}

fn line(reply: &Reply) -> Vec<u8> {
    // Ending `false` would mean that the protocol cannot be written down, and its own tests see to that.
    let mut line = serde_json::to_vec(reply).unwrap_or_default();
    line.push(b'\n');
    line
}

/// A pretend reader goes on even if one of its threads has failed: the test will say what is wrong.
fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}
