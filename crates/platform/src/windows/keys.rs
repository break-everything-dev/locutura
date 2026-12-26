//! Pressing keys as if a finger did.

use std::{thread::sleep, time::Duration};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC,
    MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_RETURN,
};

use super::window::Window;
use crate::{PlatformError, Target};

/// As long as a quick finger. A game that draws 30 pictures a second and looks at the keys once for each
/// still sees it.
const HELD: Duration = Duration::from_millis(40);

/// The size of an order to press a key, which Windows wants to be told.
#[expect(clippy::cast_possible_wrap, reason = "it is 40 bytes")]
const SIZE: i32 = size_of::<INPUT>() as i32;

/// Presses Enter if the game has the keyboard.
pub fn press_next(target: &Target) -> Result<bool, PlatformError> {
    if Window::in_front() != Some(Window::of(target)) {
        return Ok(false);
    }
    turn(VK_RETURN, true)?;
    sleep(HELD);
    // Whatever has the keyboard by now: a key that was pressed has to be released.
    turn(VK_RETURN, false)?;
    Ok(true)
}

/// Presses a key or releases it.
pub fn turn(key: VIRTUAL_KEY, down: bool) -> Result<(), PlatformError> {
    // Games that ask the keyboard itself, not Windows, want to know its place on the keyboard.
    // SAFETY: a call without pointers.
    let place = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) };
    let press = KEYBDINPUT {
        wVk: key,
        wScan: place as u16,
        dwFlags: if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP },
        ..Default::default()
    };
    let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: press } };
    // SAFETY: the structure is local, says that it is about the keyboard, and has the size that is named.
    let taken = unsafe { SendInput(&[input], SIZE) };
    if taken == 1 {
        Ok(())
    } else {
        let why = windows::core::Error::from_thread().message();
        Err(PlatformError::System { what: "Pressing a key for you", why })
    }
}

/// Moves the mouse there and presses its left button.
#[cfg(any(test, feature = "testing"))]
pub fn click(left: i32, top: i32) -> Result<(), PlatformError> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

    let failed = super::failed("Clicking");
    // SAFETY: a call without pointers.
    unsafe { SetCursorPos(left, top) }.map_err(&failed)?;
    let button = |what: MOUSE_EVENT_FLAGS| {
        sleep(HELD);
        let press = MOUSEINPUT { dwFlags: what, ..Default::default() };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: press } };
        // SAFETY: as in `turn`, except that it is about the mouse.
        match unsafe { SendInput(&[input], SIZE) } {
            1 => Ok(()),
            _ => Err(failed(windows::core::Error::from_thread())),
        }
    };
    button(MOUSEEVENTF_LEFTDOWN)?;
    button(MOUSEEVENTF_LEFTUP)
}
