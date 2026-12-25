//! The reader as it really runs, with its threads and its socket, on a made-up game at true speed.
//!
//! One test only, because one process can have one reader: the address comes from the environment.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::io::{BufRead as _, BufReader, Write as _};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, Stream, ToFsName as _};
use locutura_casting::Folders;
use locutura_protocol::{Answer, Letter, News, Reply, Request, Status, VERSION, address};
use locutura_reader::rehearsal::{MadeUpGame, NobodyListens, world};
use locutura_reader::{StartError, run_in};
use locutura_testkit::{Playthrough, Stage, Story, Style};

const STORY: &str =
    "Cast: Ada\nThe harbour was quiet.\nAda: Good morning, everybody. Did you sleep?\nNobody had.";

/// A client as simple as can be.
struct Caller {
    line: BufReader<Stream>,
    asked: u64,
    news: Vec<News>,
}

impl Caller {
    fn call() -> Self {
        let begun = Instant::now();
        let stream = loop {
            match Stream::connect(address().to_fs_name::<GenericFilePath>().unwrap()) {
                Ok(stream) => break stream,
                Err(_) if begun.elapsed() < Duration::from_secs(10) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(error) => panic!("nobody opens: {error}"),
            }
        };
        let mut caller = Self { line: BufReader::new(stream), asked: 0, news: Vec::new() };
        caller.ask(Request::Hello { version: VERSION }).unwrap();
        caller
    }

    fn ask(&mut self, ask: Request) -> Result<Answer, String> {
        self.asked += 1;
        let id = self.asked;
        let letter = serde_json::to_string(&Letter { id, ask }).unwrap() + "\n";
        self.line.get_mut().write_all(letter.as_bytes()).unwrap();
        loop {
            match self.hear().unwrap() {
                Reply::Ok { id: answered, ok } if answered == id => return Ok(*ok),
                Reply::Failed { id: answered, failed } if answered == id => return Err(failed),
                Reply::News { news } => self.news.push(*news),
                other => panic!("an answer to nothing: {other:?}"),
            }
        }
    }

    fn hear(&mut self) -> Option<Reply> {
        let mut line = String::new();
        self.line.read_line(&mut line).ok().filter(|&count| count > 0)?;
        Some(serde_json::from_str(&line).unwrap())
    }

    /// Listens until how things are is like that, and returns every line that was said meanwhile.
    fn listen_until(&mut self, is_so: impl Fn(&Status) -> bool) -> Vec<(String, String)> {
        let begun = Instant::now();
        let mut said: Vec<(String, String)> = Vec::new();
        loop {
            assert!(begun.elapsed() < Duration::from_secs(40), "it does not happen; so far: {said:?}");
            let Some(Reply::News { news }) = self.hear() else { panic!("the line is dead") };
            let News::Status { status } = *news else { continue };
            if let Some(line) = &status.line {
                match said.last_mut() {
                    Some((who, text)) if *who == line.who && line.text.starts_with(text.as_str()) => {
                        text.clone_from(&line.text);
                    }
                    _ => said.push((line.who.clone(), line.text.clone())),
                }
            }
            if is_so(&status) {
                return said;
            }
        }
    }
}

#[test]
fn a_game_is_read_aloud_and_a_client_follows() {
    let home = tempfile::tempdir().unwrap();
    // SAFETY: nothing else runs in this process yet.
    #[expect(unsafe_code, reason = "the address of the socket comes from the environment")]
    unsafe {
        std::env::set_var("LOCUTURA_HOME", home.path());
    }
    let folders = Folders::within(home.path());
    let began = Instant::now();
    let stage = Stage::new(Story::parse(STORY).unwrap(), Style::default(), 640, 360);
    let time = Arc::new(move || began.elapsed());
    let game = MadeUpGame::new(Playthrough::new(stage, None), (640, 360), time);
    let world = world(&game, Arc::new(NobodyListens));
    let reader = thread::spawn({
        let (world, folders) = (world.clone(), folders.clone());
        move || run_in(world, &folders)
    });

    let mut caller = Caller::call();
    let Ok(Answer::Settings { mut settings }) = caller.ask(Request::Settings) else { panic!("no settings") };
    settings.reading.press_next = true;
    settings.reading.press_next_after = 300;
    caller.ask(Request::SaveSettings { settings }).unwrap();
    caller.ask(Request::Follow).unwrap();
    let Ok(Answer::Targets { targets }) = caller.ask(Request::Targets) else { panic!("no windows") };
    caller.ask(Request::Watch { target: targets[0].id, profile: None }).unwrap();

    // Without areas and without a cast: all of that is found while it runs.
    let is_last = |status: &Status| status.line.as_ref().is_some_and(|line| line.text == "Nobody had.");
    let said = caller.listen_until(is_last);
    let texts: Vec<&str> = said.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts, ["The harbour was quiet.", "Good morning, everybody. Did you sleep?", "Nobody had."]);

    assert!(matches!(run_in(world, &folders), Err(StartError::Running)), "one reader is enough");
    let mut second = Caller::call();
    assert!(matches!(second.ask(Request::Status), Ok(Answer::Status { .. })));

    caller.ask(Request::Quit).unwrap();
    let last = std::iter::from_fn(|| caller.hear()).last();
    assert_eq!(last, Some(Reply::News { news: Box::new(News::Bye) }));
    reader.join().unwrap().unwrap();
    let settings = std::fs::read_to_string(home.path().join("settings.toml")).unwrap();
    assert!(settings.contains("press_next = true"), "{settings}");
}
