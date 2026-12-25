//! The made-up game as a puppet: a real window whose picture we know at every moment.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread::sleep,
    time::{Duration, Instant},
};

use locutura_core::Picture;
use locutura_platform::{Target, targets};
use locutura_testkit::{Stage, Story, Style, Truth};

/// Longer than anything takes that is not broken, even on a busy machine.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub struct Puppet {
    game: Child,
    orders: ChildStdin,
    answers: Receiver<String>,
    stage: Stage,
    /// The size of the picture as the game has said it last.
    size: (u32, u32),
}

impl Puppet {
    /// Opens a window with a picture of that size.
    pub fn open(width: u32, height: u32) -> Self {
        locutura_platform::set_up_process().unwrap();
        let mut game = Command::new(env!("CARGO_BIN_EXE_mock-game"))
            .args(["--puppet", "--size", &format!("{width}x{height}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(game.stdout.take().unwrap());
        let (tell, answers) = channel();
        std::thread::spawn(move || output.lines().map_while(Result::ok).try_for_each(|line| tell.send(line)));
        let orders = game.stdin.take().unwrap();
        let stage = Stage::new(Story::sample(), Style::default(), width, height);
        let mut puppet = Self { game, orders, answers, stage, size: (width, height) };
        puppet.wait_for_drawing(0, 0);
        puppet
    }

    /// Gives an order.
    pub fn order(&mut self, order: &str) {
        writeln!(self.orders, "{order}").unwrap();
    }

    /// Has the game draw a moment, and returns what is on the window after that.
    pub fn show(&mut self, beat: usize, millis: u64) -> (Picture, Truth) {
        self.order(&format!("show {beat} {millis}"));
        self.wait_for_drawing(beat, millis);
        self.picture_of(beat, millis)
    }

    /// What a moment looks like in the present size of the window.
    pub fn picture_of(&mut self, beat: usize, millis: u64) -> (Picture, Truth) {
        // Whatever the game has said since may mean that the size is another one by now.
        while let Ok(answer) = self.answers.try_recv() {
            self.note(&answer);
        }
        self.stage.resize(self.size.0, self.size.1);
        let mut picture = Picture::default();
        let truth = self.stage.draw(beat, Duration::from_millis(millis), &mut picture);
        (picture, truth)
    }

    /// Waits until the game says something, and returns what follows the word.
    pub fn wait_for(&mut self, word: &str) -> String {
        loop {
            let answer =
                self.answers.recv_timeout(PATIENCE).unwrap_or_else(|_| panic!("never heard “{word}”"));
            self.note(&answer);
            if let Some(rest) = answer.strip_prefix(word) {
                return rest.trim().to_owned();
            }
        }
    }

    /// The window as Locutura sees it.
    pub fn target(&self) -> Target {
        let process = self.game.id();
        until("the game is among the windows", || {
            targets().unwrap().into_iter().find(|target| target.process == process)
        })
    }

    fn wait_for_drawing(&mut self, beat: usize, millis: u64) {
        while !self.wait_for("drawn").starts_with(&format!("{beat} {millis} ")) {}
    }

    fn note(&mut self, answer: &str) {
        let numbers: Vec<u32> = answer.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        if let ("drawn", [_, _, width, height]) = (answer.split(' ').next().unwrap_or_default(), &numbers[..])
        {
            self.size = (*width, *height);
        }
    }
}

impl Drop for Puppet {
    fn drop(&mut self) {
        // The game may have ended already. If not, it must not outlive the test.
        let _ = self.game.kill();
        let _ = self.game.wait();
    }
}

/// Asks again and again until there is an answer.
pub fn until<T>(what: &str, mut ask: impl FnMut() -> Option<T>) -> T {
    let begun = Instant::now();
    loop {
        if let Some(answer) = ask() {
            return answer;
        }
        assert!(begun.elapsed() < PATIENCE, "waited in vain until {what}");
        sleep(Duration::from_millis(10));
    }
}
