//! The connection to the reader, and starting it if it is not there.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fmt};

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, Stream, ToFsName as _};
use locutura_protocol::{Answer, Letter, News, Reply, Request, VERSION, address};

/// How long the reader may take to start.
const PATIENCE: Duration = Duration::from_secs(15);
/// How often to knock meanwhile.
const KNOCK: Duration = Duration::from_millis(50);

/// Why a command did not do what it should.
#[derive(Debug)]
pub enum Trouble {
    /// Because of this, as sentences for people.
    Failed(String),
    /// There is no reader, and the command makes no sense without one.
    NotRunning,
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(why) => formatter.write_str(why),
            Self::NotRunning => formatter.write_str("Locutura is not running. `locutura play` starts it."),
        }
    }
}

impl<T: Into<String>> From<T> for Trouble {
    fn from(why: T) -> Self {
        Self::Failed(why.into())
    }
}

/// The line to the reader.
pub struct Client {
    line: BufReader<Stream>,
    asked: u64,
}

impl Client {
    /// Connects to the reader that is running.
    pub fn call() -> Result<Self, Trouble> {
        let stream = knock().map_err(|_| Trouble::NotRunning)?;
        let mut client = Self { line: BufReader::new(stream), asked: 0 };
        match client.ask(Request::Hello { version: VERSION }) {
            // It was about to end when we came in.
            Err(Trouble::Failed(why)) if why == BROKEN => Err(Trouble::NotRunning),
            answer => answer.map(|_| client),
        }
    }

    /// Connects to the reader, and starts it in the background if there is none.
    pub fn call_or_start() -> Result<Self, Trouble> {
        match Self::call() {
            Err(Trouble::NotRunning) => {}
            result => return result,
        }
        start()?;
        let begun = Instant::now();
        loop {
            match Self::call() {
                Err(Trouble::NotRunning) if begun.elapsed() < PATIENCE => thread::sleep(KNOCK),
                Err(Trouble::NotRunning) => {
                    return Err(
                        "The reader was started but does not answer. Start `locutura service` in another \
                                terminal to see what it says."
                            .into(),
                    );
                }
                Ok(client) => {
                    // On the side, so that whoever reads the answer is not disturbed.
                    let _ = writeln!(
                        io::stderr(),
                        "The reader now runs in the background. `locutura quit` ends it."
                    );
                    return Ok(client);
                }
                result => return result,
            }
        }
    }

    /// Asks for something and waits for the answer.
    pub fn ask(&mut self, ask: Request) -> Result<Answer, Trouble> {
        self.asked += 1;
        let id = self.asked;
        let mut letter = serde_json::to_string(&Letter { id, ask }).map_err(|error| error.to_string())?;
        letter.push('\n');
        self.line.get_mut().write_all(letter.as_bytes()).map_err(|_| BROKEN)?;
        loop {
            match self.hear()? {
                Reply::Ok { id: answered, ok } if answered == id => return Ok(*ok),
                Reply::Failed { id: answered, failed } if answered == id => return Err(failed.into()),
                Reply::Ok { .. } | Reply::Failed { .. } | Reply::News { .. } => {}
            }
        }
    }

    /// Waits for the next thing that happens. To be called after [`Request::Follow`].
    pub fn next_news(&mut self) -> Result<News, Trouble> {
        loop {
            if let Reply::News { news } = self.hear()? {
                return Ok(*news);
            }
        }
    }

    fn hear(&mut self) -> Result<Reply, Trouble> {
        let mut line = String::new();
        let count = self.line.read_line(&mut line).map_err(|_| BROKEN)?;
        if count == 0 {
            return Err(BROKEN.into());
        }
        serde_json::from_str(&line).map_err(|_| {
            "The reader gave an answer that this program does not understand. Type `locutura quit` and try again."
                .into()
        })
    }
}

const BROKEN: &str = "The reader has ended.";

fn knock() -> io::Result<Stream> {
    Stream::connect(address().to_fs_name::<GenericFilePath>()?)
}

/// Starts ourselves once more, as the reader, and leaves it to itself.
fn start() -> Result<(), Trouble> {
    let program = env::current_exe().map_err(|error| error.to_string())?;
    let mut command = Command::new(program);
    command.arg("service").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    apart(&mut command);
    command.spawn().map(drop).map_err(|why| format!("The reader could not be started: {why}.").into())
}

#[cfg(windows)]
fn apart(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    /// Without it, a black window of the console would appear over the game.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn apart(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    // A group of its own, so that Ctrl+C in this terminal does not end the reading.
    command.process_group(0);
}
