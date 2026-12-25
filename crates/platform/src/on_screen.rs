//! What has to hold for the shortcuts of every system.

use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};

use crate::{Listening, PlatformError, Shortcut, listen, system::press};

fn shortcut(text: &str) -> Shortcut {
    text.parse().unwrap()
}

fn listen_to(wanted: &[&'static str]) -> (Listening, Vec<PlatformError>, Receiver<&'static str>) {
    let (tell, told) = unbounded();
    let wanted: Vec<_> = wanted.iter().map(|&text| (shortcut(text), text)).collect();
    let (listening, refused) = listen(&wanted, tell);
    (listening, refused, told)
}

/// One after the other: the keyboard is the same for all tests.
#[test]
#[ignore = "needs a screen"]
fn shortcuts_work_until_they_are_dropped_and_belong_to_one_program_only() {
    let long = Duration::from_secs(5);
    let (first, refused, told) = listen_to(&["Shift+F7", "Ctrl+Alt+Insert"]);
    assert!(refused.is_empty(), "{refused:?}");
    for wanted in ["Ctrl+Alt+Insert", "Shift+F7", "Shift+F7"] {
        press(shortcut(wanted)).unwrap();
        assert_eq!(told.recv_timeout(long), Ok(wanted));
    }
    press(shortcut("Shift+F8")).unwrap();
    press(shortcut("Shift+F7")).unwrap();
    assert_eq!(told.recv_timeout(long), Ok("Shift+F7"), "nobody has asked for Shift+F8");

    let (second, refused, told_too) = listen_to(&["Shift+F7", "Shift+F9"]);
    assert!(
        matches!(&refused[..], [PlatformError::ShortcutTaken(which)] if which == "Shift+F7"),
        "{refused:?}"
    );
    press(shortcut("Shift+F9")).unwrap();
    assert_eq!(told_too.recv_timeout(long), Ok("Shift+F9"), "the others work all the same");

    drop((first, second));
    let (_third, refused, told) = listen_to(&["Shift+F7"]);
    assert!(refused.is_empty(), "it is free again: {refused:?}");
    press(shortcut("Shift+F7")).unwrap();
    assert_eq!(told.recv_timeout(long), Ok("Shift+F7"));
}
