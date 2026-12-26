//! Shortcuts that work while the game has the keyboard.

use std::{sync::mpsc, thread::JoinHandle};

use windows::Win32::{
    Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{
            HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
            VIRTUAL_KEY, VK_DELETE, VK_DOWN, VK_END, VK_F1, VK_HOME, VK_INSERT, VK_LEFT, VK_NEXT, VK_PAUSE,
            VK_PRIOR, VK_RIGHT, VK_UP,
        },
        WindowsAndMessaging::{
            GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
        },
    },
};

use super::failed;
use crate::{
    PlatformError, Shortcut,
    shortcut::{Key, NamedKey},
};

/// A thread that sleeps until one of the shortcuts is pressed.
pub struct Listening {
    /// What Windows calls the thread.
    id: u32,
    thread: Option<JoinHandle<()>>,
}

/// Registers the shortcuts and calls `pressed` with the number of each one that is pressed. Also returns
/// what could not be registered.
pub fn listen(
    shortcuts: Vec<Shortcut>,
    pressed: impl Fn(usize) + Send + 'static,
) -> Result<(Listening, Vec<PlatformError>), PlatformError> {
    let (report, reported) = mpsc::sync_channel(1);
    // Windows sends a shortcut to the thread that has registered it, and forgets it when that thread ends.
    let wait = move || {
        let mut message = MSG::default();
        // SAFETY: the pointer is to a local variable. Looking for a message gives the thread its queue, so
        // that nothing is lost that is sent to it from now on.
        unsafe {
            let _ = PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE);
        }
        let refused = (0..).zip(&shortcuts).filter_map(|(number, &wanted)| register(number, wanted).err());
        // SAFETY: a call without conditions.
        let id = unsafe { GetCurrentThreadId() };
        if report.send((id, refused.collect())).is_err() {
            return;
        }
        // SAFETY: as above. The function sleeps until there is a message and returns 0 for `WM_QUIT`.
        while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
            if message.message == WM_HOTKEY {
                pressed(message.wParam.0);
            }
        }
    };
    let thread = std::thread::Builder::new().name("shortcuts".to_owned()).spawn(wait);
    let no_thread = |why: String| PlatformError::System { what: "Waiting for shortcuts", why };
    let thread = thread.map_err(|why| no_thread(why.to_string()))?;
    let (id, refused) = reported.recv().map_err(|why| no_thread(why.to_string()))?;
    Ok((Listening { id, thread: Some(thread) }, refused))
}

impl Drop for Listening {
    fn drop(&mut self) {
        // SAFETY: a call without pointers. The thread has a queue and lives until it gets this message.
        let sent = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if sent.is_ok()
            && let Some(thread) = self.thread.take()
        {
            // It can only have panicked in `pressed`, and has said so then.
            let _ = thread.join();
        }
    }
}

fn register(number: i32, shortcut: Shortcut) -> Result<(), PlatformError> {
    // Holding the keys down is one press, not many.
    let mut held = MOD_NOREPEAT;
    for (wanted, key) in [
        (shortcut.shift, MOD_SHIFT),
        (shortcut.control, MOD_CONTROL),
        (shortcut.alt, MOD_ALT),
        (shortcut.logo, MOD_WIN),
    ] {
        held |= if wanted { key } else { HOT_KEY_MODIFIERS(0) };
    }
    // SAFETY: a call without pointers; the shortcut goes to the calling thread.
    match unsafe { RegisterHotKey(None, number, held, u32::from(code(shortcut.key).0)) } {
        Err(error) if error.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() => {
            Err(PlatformError::ShortcutTaken(shortcut.to_string()))
        }
        result => result.map_err(failed("Registering a shortcut")),
    }
}

/// What Windows calls a key.
pub fn code(key: Key) -> VIRTUAL_KEY {
    match key {
        Key::Function(number) => VIRTUAL_KEY(VK_F1.0 + u16::from(number) - 1),
        Key::Typed(letter) => VIRTUAL_KEY(u16::from(letter)),
        Key::Named(key) => match key {
            NamedKey::Insert => VK_INSERT,
            NamedKey::Delete => VK_DELETE,
            NamedKey::Home => VK_HOME,
            NamedKey::End => VK_END,
            NamedKey::PageUp => VK_PRIOR,
            NamedKey::PageDown => VK_NEXT,
            NamedKey::Pause => VK_PAUSE,
            NamedKey::Left => VK_LEFT,
            NamedKey::Right => VK_RIGHT,
            NamedKey::Up => VK_UP,
            NamedKey::Down => VK_DOWN,
        },
    }
}

/// Presses a shortcut as a hand would.
#[cfg(any(test, feature = "testing"))]
pub fn press(shortcut: Shortcut) -> Result<(), PlatformError> {
    use super::keys::turn;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT};

    let held = [
        (shortcut.shift, VK_SHIFT),
        (shortcut.control, VK_CONTROL),
        (shortcut.alt, VK_MENU),
        (shortcut.logo, VK_LWIN),
    ];
    let held = held.into_iter().filter(|(wanted, _)| *wanted).map(|(_, key)| key);
    let keys: Vec<_> = held.chain([code(shortcut.key)]).collect();
    keys.iter().try_for_each(|&key| turn(key, true))?;
    keys.iter().rev().try_for_each(|&key| turn(key, false))
}
