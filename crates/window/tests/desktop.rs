//! What somebody in front of the screen sees: the program as players have it, beside the real reader and over
//! the made-up game. A program can be alive, connected and content, and still show nothing.
//!
//! `scripts/check-desktop.sh` builds what it needs and runs it.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use locutura_platform::{OnScreen, Seen, click, on_show, press, set_up_process};

/// How long anything may take. A computer that does it for the first time is slow.
const LONGEST: Duration = Duration::from_secs(40);

/// How the titles begin. The system adds our name, each with a dash of its own.
const PANEL: &str = "Panel";
const MARKING: &str = "Mark the text box";

/// A program that is ended together with the test, whatever happens.
struct Running(Child);

impl Running {
    /// Starts a program that lies beside the window.
    fn start(name: &str, arguments: &[&str]) -> Self {
        let mut command = beside_the_window(name);
        let command = command.args(arguments).env_remove("QT_QPA_PLATFORM");
        Self(command.stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap())
    }

    /// Its window whose title begins like this, as soon as it is on the screen.
    fn shows(&self, title: &str) -> Seen {
        let mine = |seen: &&Seen| seen.process == self.0.id() && seen.title.starts_with(title);
        within_time(&format!("“{title}” can be seen"), || on_show().unwrap().iter().find(mine).cloned())
    }

    /// Waits until there is no such window on the screen any more.
    fn hides(&self, title: &str) {
        let mine = |seen: &Seen| seen.process == self.0.id() && seen.title.starts_with(title);
        within_time(&format!("“{title}” is gone"), || {
            (!on_show().unwrap().iter().any(mine)).then_some(())
        });
    }

    fn has_keyboard(&self) -> bool {
        on_show().unwrap().iter().any(|seen| seen.process == self.0.id() && seen.has_keyboard)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn beside_the_window(name: &str) -> Command {
    let window = Path::new(env!("CARGO_BIN_EXE_locutura-window"));
    Command::new(window.with_file_name(format!("{name}{}", env::consts::EXE_SUFFIX)))
}

fn within_time<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let begun = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(begun.elapsed() < LONGEST, "not so: {what}. On the screen: {:#?}", on_show());
        thread::sleep(Duration::from_millis(100));
    }
}

/// Takes a picture of this part of the screen if somebody wants to look at it later. What else is on a desktop does
/// not belong in it.
fn photograph(name: &str, part: OnScreen) {
    let Some(folder) = env::var_os("LOCUTURA_PICTURES").map(PathBuf::from) else { return };
    // What has just been opened is still being drawn.
    thread::sleep(Duration::from_millis(1500));
    let file = folder.join(format!("{name}.png"));
    let mut photographer = if cfg!(windows) {
        let mut command = Command::new("powershell");
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/photograph-desktop.ps1");
        let OnScreen { left, top, width, height } = part;
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script]).arg(&file);
        command.args([left.to_string(), top.to_string(), width.to_string(), height.to_string()]);
        command
    } else {
        let mut command = Command::new("import");
        // The screen of a test on Linux is its own and holds nothing else.
        command.args(["-window", "root"]).arg(&file);
        command
    };
    assert!(photographer.status().unwrap().success(), "no picture of {name}");
}

/// Whether one place lies within another.
fn lies_in(inner: OnScreen, outer: OnScreen) -> bool {
    let end = |start: i32, length: u32| i64::from(start) + i64::from(length);
    inner.left >= outer.left
        && inner.top >= outer.top
        && end(inner.left, inner.width) <= end(outer.left, outer.width)
        && end(inner.top, inner.height) <= end(outer.top, outer.height)
}

#[test]
#[ignore = "needs a desktop"]
fn every_window_can_be_seen_and_the_panel_leaves_the_keyboard_to_the_game() {
    set_up_process().unwrap();
    let home = env::temp_dir().join(format!("locutura-desktop-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    // Whoever closes the window for the first time is told where it goes, which would be in the way here.
    fs::write(home.join("window.json"), r#"{"told_about_closing": true}"#).unwrap();
    // SAFETY: the only other thread is the one that waits for this test.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var("LOCUTURA_HOME", &home);
    }

    let _reader = Running::start("locutura", &["service", "--silent"]);
    let window = Running::start("locutura-window", &[]);
    let place = window.shows("Locutura").place;
    assert!(place.width >= 700 && place.height >= 500, "it is large enough to be read: {place:?}");
    photograph("first-start", place);

    // Windows gives the keyboard to what people have started themselves, and to what they click on. At the
    // bottom left there is nothing to press.
    click(place.left + 20, place.top + place.height.cast_signed() - 20).unwrap();
    within_time("the window has the keyboard", || window.has_keyboard().then_some(()));
    press("Alt+F4".parse().unwrap()).unwrap();
    window.hides("Locutura");
    assert!(Running::start("locutura-window", &[]).0.wait().unwrap().success());
    photograph("opened-again", window.shows("Locutura").place);

    let mut game = Running::start("mock-game", &["--borderless", "--puppet"]);
    game.0.stdin.as_mut().unwrap().write_all(b"show 4 60000\nfront\n").unwrap();
    let title = locutura_testkit::Story::sample().title;
    let screen = game.shows(&title).place;
    within_time("the game has the keyboard", || game.has_keyboard().then_some(()));
    // Without the files for reading it says so, but it knows which game is meant.
    let _ = beside_the_window("locutura").args(["play", "--window", &title]).status();

    press("Shift+F1".parse().unwrap()).unwrap();
    let panel = window.shows(PANEL);
    photograph("panel", screen);
    assert!(panel.place.width >= 200 && panel.place.height >= 200, "{:?}", panel.place);
    assert!(lies_in(panel.place, screen), "{:?} is not within {screen:?}", panel.place);
    assert!(game.has_keyboard(), "the game keeps the keyboard");
    let order: Vec<String> = on_show().unwrap().into_iter().map(|seen| seen.title).collect();
    let at = |wanted: &str| order.iter().position(|title| title.starts_with(wanted));
    assert!(at(PANEL) < at(&title), "the panel lies above the game: {order:?}");

    press("Shift+F1".parse().unwrap()).unwrap();
    window.hides(PANEL);
    assert!(game.has_keyboard());

    press("Shift+F1".parse().unwrap()).unwrap();
    let OnScreen { left, top, width, height } = window.shows(PANEL).place;
    // The last button of the panel, at the bottom right, is the one for the text box.
    click(left + width.cast_signed() * 3 / 4, top + height.cast_signed() - 37).unwrap();
    within_time("the marking lies exactly on the game", || {
        (window.shows(MARKING).place == screen).then_some(())
    });
    photograph("marking", screen);
    within_time("the marking has the keyboard", || window.has_keyboard().then_some(()));
    window.hides(PANEL);
    press("Alt+F4".parse().unwrap()).unwrap();
    window.hides(MARKING);
    let _ = beside_the_window("locutura").arg("quit").status();
    drop((window, game));

    // Whoever has never closed the window before is asked what closing means, but that must not keep a program that
    // is told to end.
    fs::remove_file(home.join("window.json")).unwrap();
    let mut window = Running::start("locutura-window", &[]);
    window.shows("Locutura");
    assert!(locutura_protocol::dismiss_window(), "the window leaves when it is asked to");
    within_time("the program has ended", || window.0.try_wait().unwrap());
    let _ = beside_the_window("locutura").arg("quit").status();
    let _ = fs::remove_dir_all(home);
}
