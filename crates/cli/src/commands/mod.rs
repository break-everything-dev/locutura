//! What each command does.

mod bench;
mod games;
mod life;
mod people;
mod reading;
mod settings;
mod voices;

use std::io::{self, IsTerminal as _, Write as _};

use locutura_protocol::{Answer, Request, Status};

use crate::arguments::Command;
use crate::client::{Client, Trouble};
use crate::show;

pub use bench::bench;
pub use life::{quit, uninstall};

type Done = Result<(), Trouble>;

/// A line to the reader, and how to print what it says.
pub struct Session {
    client: Client,
    json: bool,
}

/// Does what was typed.
pub fn run(command: Command, json: bool) -> Done {
    // Whoever asks how things are does not want to change them by asking, and where nobody runs there is nothing
    // to stop.
    let needs_nobody = matches!(
        command,
        Command::Status { .. }
            | Command::Stop
            | Command::Pause
            | Command::Resume
            | Command::Skip
            | Command::Repeat
            | Command::Describe
    );
    let client = match if needs_nobody { Client::call() } else { Client::call_or_start() } {
        Err(Trouble::NotRunning) if matches!(command, Command::Stop) => {
            return if json { print_json(&Answer::Done) } else { say(NOTHING_READ) };
        }
        client => client?,
    };
    let mut session = Session { client, json };
    match command {
        Command::Play { window, game } => session.play(window.as_deref(), game),
        Command::Stop => session.stop(),
        Command::Targets => session.show(Request::Targets),
        Command::Status { follow } => session.status(follow),
        Command::Pause => session.tell_and_say(Request::Pause, "Paused. `locutura resume` goes on."),
        Command::Resume => session.tell_and_say(Request::Resume, "It goes on."),
        Command::Skip => session.skip(),
        Command::Repeat => session.repeat(),
        Command::Describe => session.tell(Request::Describe),
        Command::Pace { pace: Some(pace) } => session.tell(Request::SetPace { pace }),
        Command::Pace { pace: None } => session.setting("speech.pace"),
        Command::Volume { volume: Some(volume) } => session.tell(Request::SetVolume { volume }),
        Command::Volume { volume: None } => session.setting("speech.volume"),
        Command::Areas(areas) => session.areas(areas),
        Command::Game(game) => session.game(game),
        Command::Research(research) => session.research(research),
        Command::Cast { game } => session.cast(game),
        Command::Voice(voice) => session.voice(&voice),
        Command::Person(person) => session.person(&person),
        Command::Words(words) => session.words(words),
        Command::Engines => session.show(Request::Engines),
        Command::Voices { engine } => session.voices(engine),
        Command::Say { text, voice, engine } => session.say(text, voice.as_deref(), engine),
        Command::Downloads => session.show(Request::Downloads),
        Command::Fetch { ids } => session.fetch(ids),
        Command::Discard { id } => session.tell(Request::Discard { id }),
        Command::Settings { key: None, .. } => session.settings(),
        Command::Settings { key: Some(key), value: None } => session.setting(&key),
        Command::Settings { key: Some(key), value: Some(value) } => session.set(&key, &value),
        Command::Key(key) => session.key(&key),
        Command::Devices => session.show(Request::Devices),
        Command::Hosts => session.show(Request::Hosts),
        // These need no line to the reader.
        Command::Service { .. } | Command::Bench(_) | Command::Quit | Command::Uninstall { .. } => Ok(()),
    }
}

impl Session {
    /// Asks and prints the answer.
    fn show(&mut self, request: Request) -> Done {
        let answer = self.client.ask(request)?;
        self.print(&answer)
    }

    /// Asks for something that is done without a word.
    fn tell(&mut self, request: Request) -> Done {
        self.show(request)
    }

    /// Asks for something that is done without a word, and says that it has been.
    fn tell_and_say(&mut self, request: Request, text: &str) -> Done {
        let answer = self.client.ask(request)?;
        if self.json { print_json(&answer) } else { say(text) }
    }

    fn print(&self, answer: &Answer) -> Done {
        if self.json {
            return print_json(answer);
        }
        say(&show::text(answer))
    }

    fn how_things_are(&mut self) -> Result<Status, Trouble> {
        match self.client.ask(Request::Status)? {
            Answer::Status { status } => Ok(*status),
            _ => Err(NONSENSE.into()),
        }
    }

    /// The profile that is meant: the named one, or that of the game.
    fn game_or_current(&mut self, id: Option<String>) -> Result<String, Trouble> {
        match id {
            Some(id) => Ok(id),
            None => self.how_things_are()?.profile.ok_or_else(|| {
                "No game is being read. Name a profile; `locutura game list` shows them.".into()
            }),
        }
    }
}

/// What `stop` says if there is nothing to stop.
const NOTHING_READ: &str = "Nothing is being read.";

/// What should not happen between a reader and a client of the same version.
const NONSENSE: &str = "The reader gave an answer that does not belong to the question.";

/// Prints something for other programs, in one line.
fn print_json(what: &impl serde::Serialize) -> Done {
    say(&serde_json::to_string(what).map_err(|error| error.to_string())?)
}

/// Prints something, unless there is nothing. If nobody reads any more, as behind `head`, that is no mistake.
fn say(text: &str) -> Done {
    if text.is_empty() {
        return Ok(());
    }
    match writeln!(io::stdout(), "{text}") {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error.to_string().into()),
        _ => Ok(()),
    }
}

/// Asks a person for a line. Without one at the keyboard there is no answer.
fn ask_person(question: &str) -> Option<String> {
    if !io::stdin().is_terminal() {
        return None;
    }
    let mut out = io::stderr();
    write!(out, "{question} ").and_then(|()| out.flush()).ok()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line).ok()?;
    Some(line.trim().to_owned())
}
