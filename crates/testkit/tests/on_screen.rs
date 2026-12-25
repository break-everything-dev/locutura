//! The made-up game in a real window, looked at through `locutura-platform`.
//!
//! ```bash
//! cargo test -p locutura-testkit --test on_screen -- --ignored --test-threads 1
//! ```
//!
//! One after the other, because only one window can have the keyboard. On Linux a window manager has to be
//! running.

#![expect(clippy::unwrap_used, reason = "a test that cannot look has failed")]

mod puppet;

use std::{thread::sleep, time::Duration};

use locutura_core::{Area, PIXEL, Picture};
use locutura_platform::{Camera, PlatformError, Shot, foreground, open, press_next, targets};
use puppet::{Puppet, until};

/// Time enough to read every line of the story to its end.
const COMPLETE: u64 = 10_000;

/// The colours of every pixel. The fourth byte means nothing and differs between systems.
fn same_colours(one: &Picture, other: &Picture) -> bool {
    (one.width(), one.height()) == (other.width(), other.height())
        && one
            .bytes()
            .chunks(PIXEL)
            .zip(other.bytes().chunks(PIXEL))
            .all(|(one, other)| one[..3] == other[..3])
}

/// Takes pictures until one looks like that, as it has to sooner or later.
fn wait_to_see(camera: &mut dyn Camera, area: Area, wanted: &Picture) {
    wait_to_see_in(camera, area, wanted, &mut Picture::default());
}

/// The same for an area that has been looked at before, with the picture that came of it: if nothing is new
/// since then, it is left as it was.
fn wait_to_see_in(camera: &mut dyn Camera, area: Area, wanted: &Picture, picture: &mut Picture) {
    let part = wanted.part(area.in_pixels(wanted.width(), wanted.height()));
    until("the picture looks like the game", || {
        camera.shoot(area, picture).unwrap();
        same_colours(picture, &part).then_some(())
    });
}

/// Takes pictures until nothing has been new for a while. A desktop may show the same picture twice.
fn wait_for_rest(camera: &mut dyn Camera, area: Area) {
    let mut picture = Picture::default();
    let mut quiet = 0;
    until("nothing moves", || {
        quiet = if camera.shoot(area, &mut picture).unwrap() == Shot::Same { quiet + 1 } else { 0 };
        (quiet == 20).then_some(())
    });
}

/// Gives the game the keyboard. Windows does not let a program take it whenever it likes.
fn bring_to_front(game: &mut Puppet) {
    let target = game.target();
    game.order("front");
    until("the game has the keyboard", || (foreground().unwrap()? == target).then_some(()));
}

fn text_box() -> Area {
    Area::new(0.05, 0.68, 0.9, 0.3).unwrap()
}

#[test]
#[ignore = "needs a screen"]
fn the_game_is_found() {
    let mut game = Puppet::open(800, 450);
    let target = game.target();
    assert_eq!(target.title, "The Last Lamp of Averley");
    assert!(target.program.starts_with("mock-game"), "{target:?}");
    assert!(targets().unwrap().iter().all(|other| other.process != std::process::id()));
    bring_to_front(&mut game);
}

#[test]
#[ignore = "needs a screen"]
fn pictures_are_what_the_game_has_drawn_to_the_last_pixel() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    assert_eq!(camera.size(), (1280, 720));
    let corner = Area::new(0.013, 0.021, 0.21, 0.33).unwrap();
    for (beat, millis) in [(0, 700), (1, 400), (1, COMPLETE), (9, 300), (11, COMPLETE), (20, COMPLETE)] {
        let (wanted, _) = game.show(beat, millis);
        for area in [text_box(), Area::WHOLE, corner] {
            wait_to_see(&mut *camera, area, &wanted);
        }
    }
}

#[test]
#[ignore = "needs a screen"]
fn there_is_nothing_new_while_the_game_stands_still() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let (wanted, _) = game.show(3, 1000);
    let plate = Area::new(0.05, 0.6, 0.3, 0.1).unwrap();
    for area in [text_box(), plate] {
        wait_to_see(&mut *camera, area, &wanted);
    }
    wait_for_rest(&mut *camera, text_box());
    let mut picture = Picture::default();
    camera.shoot(plate, &mut picture).unwrap();
    for _ in 0..50 {
        for area in [text_box(), plate] {
            assert_eq!(
                camera.shoot(area, &mut picture).unwrap(),
                Shot::Same,
                "looking at two places in turn"
            );
        }
        sleep(Duration::from_millis(20));
    }
    game.show(3, 1100);
    until("the next letters are new", || {
        (camera.shoot(text_box(), &mut picture).unwrap() == Shot::New).then_some(())
    });
}

/// The worst that could happen: the game draws the end of a line and nothing after it, while the system
/// is busy with an earlier picture, and we never see the end.
#[test]
#[ignore = "needs a screen"]
fn the_end_of_a_line_is_never_missed() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let mut picture = Picture::default();
    for (round, looks_every) in [1, 2, 5, 1000, 3, 1000, 7].into_iter().enumerate() {
        let beat = 3 + round;
        for letter in 1..=40_u64 {
            game.show(beat, letter * 25);
            if letter % looks_every == 0 {
                camera.shoot(text_box(), &mut picture).unwrap();
            }
        }
        let (wanted, _) = game.picture_of(beat, 1000);
        wait_to_see_in(&mut *camera, text_box(), &wanted, &mut picture);
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_window_may_change_its_size() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    for order in
        ["size 960x540", "size 1111x613", "maximise", "restore", "borderless", "restore", "size 1280x720"]
    {
        game.order(order);
        // The window takes its time, and says how large it is only when it has drawn itself again.
        until(&format!("the picture is right after “{order}”"), || {
            sleep(Duration::from_millis(100));
            let (wanted, truth) = game.show(2, COMPLETE);
            let mut picture = Picture::default();
            let shot = camera.shoot(text_box(), &mut picture).unwrap();
            let part = wanted.part(text_box().in_pixels(wanted.width(), wanted.height()));
            let settled = shot == Shot::New
                && camera.size() == (wanted.width(), wanted.height())
                && same_colours(&picture, &part);
            assert!(truth.complete);
            settled.then_some(())
        });
        let (wanted, _) = game.show(4, COMPLETE);
        wait_to_see(&mut *camera, Area::WHOLE, &wanted);
    }
}

/// A game may draw itself once in its new size and then stand still until somebody presses a key.
#[test]
#[ignore = "needs a screen"]
fn a_new_size_is_seen_although_nothing_moves_after_it() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let (wanted, _) = game.show(2, COMPLETE);
    wait_to_see(&mut *camera, text_box(), &wanted);
    for size in [(900, 500), (1400, 800), (640, 360)] {
        game.order(&format!("size {}x{}", size.0, size.1));
        let wanted = until("the game has drawn itself", || {
            let (picture, _) = game.picture_of(2, COMPLETE);
            ((picture.width(), picture.height()) == size).then_some(picture)
        });
        wait_to_see(&mut *camera, text_box(), &wanted);
    }
}

/// While a window grows, there are pictures of it that are smaller than the window. Reading beyond their
/// edge once ended the program.
#[test]
#[ignore = "needs a screen"]
fn looking_while_the_window_changes_its_size_does_no_harm() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let mut picture = Picture::default();
    let states = ["maximise", "restore", "size 1500x850", "borderless", "restore", "size 700x400"];
    for order in states.into_iter().cycle().take(30) {
        game.order(order);
        for look in 0..15 {
            game.order(&format!("show 2 {}", look * 30));
            camera.shoot(Area::WHOLE, &mut picture).unwrap();
            camera.shoot(text_box(), &mut picture).unwrap();
            sleep(Duration::from_millis(look % 7));
        }
    }
    game.show(2, COMPLETE);
}

#[test]
#[ignore = "needs a screen"]
fn a_minimised_window_is_hidden_and_comes_back() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let mut picture = Picture::default();
    let (wanted, _) = game.show(5, COMPLETE);
    wait_to_see(&mut *camera, text_box(), &wanted);
    game.order("minimise");
    until("the window is hidden", || {
        (camera.shoot(text_box(), &mut picture).unwrap() == Shot::Hidden).then_some(())
    });
    assert_eq!(game.target().title, "The Last Lamp of Averley", "it can still be found");
    game.order("restore");
    until("the window is back", || {
        (camera.shoot(text_box(), &mut picture).unwrap() != Shot::Hidden).then_some(())
    });
    let (wanted, _) = game.show(6, COMPLETE);
    wait_to_see(&mut *camera, text_box(), &wanted);
}

#[test]
#[ignore = "needs a screen"]
fn what_covers_the_game_is_not_seen() {
    let mut below = Puppet::open(800, 450);
    let mut camera = open(&below.target()).unwrap();
    let _above = Puppet::open(900, 500);
    let (wanted, _) = below.show(14, COMPLETE);
    wait_to_see(&mut *camera, Area::WHOLE, &wanted);
}

#[test]
#[ignore = "needs a screen"]
fn the_end_of_the_game_is_noticed() {
    let mut game = Puppet::open(800, 450);
    let target = game.target();
    let mut camera = open(&target).unwrap();
    let mut picture = Picture::default();
    camera.shoot(Area::WHOLE, &mut picture).unwrap();
    game.order("end");
    until("the camera says so", || match camera.shoot(Area::WHOLE, &mut picture) {
        Ok(_) => None,
        Err(PlatformError::Closed) => Some(()),
        Err(other) => panic!("{other}"),
    });
    assert!(
        matches!(camera.shoot(Area::WHOLE, &mut picture), Err(PlatformError::Closed)),
        "and does not forget it"
    );
    assert!(matches!(open(&target), Err(PlatformError::Closed)));
}

#[test]
#[ignore = "needs a screen"]
fn next_is_pressed_only_if_the_game_has_the_keyboard() {
    let mut game = Puppet::open(800, 450);
    let target = game.target();
    bring_to_front(&mut game);
    assert!(press_next(&target).unwrap());
    game.wait_for("next");

    let mut other = Puppet::open(700, 400);
    bring_to_front(&mut other);
    assert!(!press_next(&target).unwrap());
}

#[test]
#[ignore = "needs a screen"]
fn lab_delay() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    let mut picture = Picture::default();
    for pause in [0_u64, 5, 40] {
        let mut took = Vec::new();
        for n in 1..=60 {
            let (wanted, _) = game.show(3, n * 25 + pause);
            let part = wanted.part(text_box().in_pixels(1280, 720));
            let begun = std::time::Instant::now();
            loop {
                camera.shoot(text_box(), &mut picture).unwrap();
                if same_colours(&picture, &part) { break; }
                sleep(Duration::from_millis(1));
            }
            took.push(begun.elapsed().as_micros());
            sleep(Duration::from_millis(pause));
        }
        took.sort_unstable();
        println!("LAB delay after pause {pause}: median {} p90 {} max {}", took[30], took[54], took[59]);
    }
}

#[test]
#[ignore = "needs a screen"]
fn lab_hold() {
    let mut game = Puppet::open(1280, 720);
    let mut camera = open(&game.target()).unwrap();
    bring_to_front(&mut game);
    let mut picture = Picture::default();
    for _ in 0..200 {
        camera.shoot(text_box(), &mut picture).unwrap();
        sleep(Duration::from_millis(50));
    }
}
