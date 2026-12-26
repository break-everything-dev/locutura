//! Keys: where they are on this keyboard, and pressing them.

use std::{thread::sleep, time::Duration};

use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    errors::ReplyError,
    protocol::{
        xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, Keycode, Keysym},
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

use super::{Desk, failed, window::Desktop};
use crate::{PlatformError, Target};

/// As long as a quick finger. A game that draws 30 pictures a second and looks at the keys once for each
/// still sees it.
const HELD: Duration = Duration::from_millis(40);
/// What X calls Enter.
const ENTER: Keysym = 0xFF0D;

/// Presses Enter if the game has the keyboard.
pub fn press_next(target: &Target) -> Result<bool, PlatformError> {
    let what = "Pressing a key for you";
    let desktop = Desktop::connect()?;
    if desktop.in_front().map_err(failed(what))?.map(u64::from) != Some(target.id) {
        return Ok(false);
    }
    let Desk { link, .. } = desktop.into_desk();
    let enter = Keyboard::read(&link).map_err(failed(what))?.key_of(ENTER);
    let enter = enter.ok_or_else(|| PlatformError::NotHere("This keyboard has no Enter key.".to_owned()))?;
    turn(&link, enter, true).map_err(failed(what))?;
    sleep(HELD);
    turn(&link, enter, false).map_err(failed(what))?;
    Ok(true)
}

/// Presses a key or releases it, and waits until that has been done.
pub fn turn(link: &RustConnection, key: Keycode, down: bool) -> Result<(), ReplyError> {
    let event = if down { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT };
    link.xtest_fake_input(event, key, CURRENT_TIME, NONE, 0, 0, 0)?.check()
}

/// Which key is where.
pub struct Keyboard {
    first: Keycode,
    /// How many meanings each key has.
    meanings: usize,
    symbols: Vec<Keysym>,
}

impl Keyboard {
    pub fn read(link: &RustConnection) -> Result<Self, ReplyError> {
        let (first, last) = (link.setup().min_keycode, link.setup().max_keycode);
        let reply = link.get_keyboard_mapping(first, last - first + 1)?.reply()?;
        Ok(Self { first, meanings: reply.keysyms_per_keycode.max(1).into(), symbols: reply.keysyms })
    }

    /// The key with that meaning.
    pub fn key_of(&self, symbol: Keysym) -> Option<Keycode> {
        let place = self.symbols.chunks(self.meanings).position(|key| key.contains(&symbol))?;
        u8::try_from(place).ok()?.checked_add(self.first)
    }
}

/// Moves the mouse there and presses its left button.
#[cfg(any(test, feature = "testing"))]
pub fn click(left: i32, top: i32) -> Result<(), PlatformError> {
    use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT};

    let Desk { link, root } = Desk::connect()?;
    let (left, top) = (left as i16, top as i16);
    for (event, button) in [(MOTION_NOTIFY_EVENT, 0), (BUTTON_PRESS_EVENT, 1), (BUTTON_RELEASE_EVENT, 1)] {
        link.xtest_fake_input(event, button, CURRENT_TIME, root, left, top, 0)
            .map_err(ReplyError::from)
            .and_then(x11rb::cookie::VoidCookie::check)
            .map_err(failed("Clicking"))?;
        sleep(HELD);
    }
    Ok(())
}
