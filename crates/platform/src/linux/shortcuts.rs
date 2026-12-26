//! Shortcuts that work while the game has the keyboard.

use std::{sync::Arc, thread::JoinHandle};

use x11rb::{
    COPY_DEPTH_FROM_PARENT,
    connection::Connection,
    errors::ReplyError,
    protocol::{
        ErrorKind, Event,
        xproto::{
            ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask, GrabMode, Keycode, Keysym,
            ModMask, Window, WindowClass,
        },
    },
    rust_connection::{ReplyOrIdError, RustConnection},
};

use super::{Desk, failed, keys::Keyboard};
use crate::{
    PlatformError, Shortcut,
    shortcut::{Key, NamedKey},
};

/// A thread that sleeps until one of the shortcuts is pressed.
pub struct Listening {
    link: Arc<RustConnection>,
    /// A window that nobody sees. A message to it ends the thread.
    bell: Window,
    thread: Option<JoinHandle<()>>,
}

/// Registers the shortcuts and calls `pressed` with the number of each one that is pressed. Also returns
/// what could not be registered.
pub fn listen(
    shortcuts: Vec<Shortcut>,
    pressed: impl Fn(usize) + Send + 'static,
) -> Result<(Listening, Vec<PlatformError>), PlatformError> {
    let what = "Registering shortcuts";
    let Desk { link, root } = Desk::connect()?;
    let keyboard = Keyboard::read(&link).map_err(failed(what))?;
    let locks = Locks::read(&link, &keyboard).map_err(failed(what))?;
    let bell = invisible_window(&link, root).map_err(failed(what))?;

    let (mut keys, mut refused) = (Vec::new(), Vec::new());
    for (number, shortcut) in shortcuts.into_iter().enumerate() {
        match grab(&link, root, &keyboard, locks, shortcut) {
            Ok(key) => keys.push((key, held(shortcut), number)),
            Err(why) => refused.push(why),
        }
    }

    let link = Arc::new(link);
    let ears = Arc::clone(&link);
    let wait = move || {
        while let Ok(event) = ears.wait_for_event() {
            match event {
                Event::KeyPress(event) => {
                    let with = ModMask::from(u16::from(event.state)) & locks.none();
                    let found = keys.iter().find(|(key, held, _)| (*key, *held) == (event.detail, with));
                    if let Some(&(.., number)) = found {
                        pressed(number);
                    }
                }
                Event::ClientMessage(event) if event.window == bell => return,
                _ => {}
            }
        }
    };
    let thread = std::thread::Builder::new().name("shortcuts".to_owned()).spawn(wait);
    let thread = thread.map_err(|why| PlatformError::System { what, why: why.to_string() })?;
    Ok((Listening { link, bell, thread: Some(thread) }, refused))
}

impl Drop for Listening {
    fn drop(&mut self) {
        let message = ClientMessageEvent::new(32, self.bell, 0u32, [0u32; 5]);
        let rung = self.link.send_event(false, self.bell, EventMask::NO_EVENT, message);
        let sent = rung.is_ok_and(|_| self.link.flush().is_ok());
        // Without a connection the thread has ended by itself.
        if let Some(thread) = self.thread.take().filter(|_| sent) {
            // It can only have panicked in `pressed`, and has said so then.
            let _ = thread.join();
        }
    }
}

fn invisible_window(link: &RustConnection, root: Window) -> Result<Window, ReplyOrIdError> {
    let window = link.generate_id()?;
    let (kind, extra) = (WindowClass::INPUT_ONLY, CreateWindowAux::new());
    link.create_window(COPY_DEPTH_FROM_PARENT, window, root, 0, 0, 1, 1, 0, kind, 0, &extra)?.check()?;
    Ok(window)
}

/// Keys like Num Lock, which X counts among those that are held down. A shortcut has to work whether they
/// are on or off, so it is registered for every combination of them.
#[derive(Clone, Copy)]
struct Locks {
    num: ModMask,
}

impl Locks {
    fn read(link: &RustConnection, keyboard: &Keyboard) -> Result<Self, ReplyError> {
        const NUM_LOCK: Keysym = 0xFF7F;
        let map = link.get_modifier_mapping()?.reply()?;
        let row = keyboard.key_of(NUM_LOCK).and_then(|key| {
            let keys_in_row = usize::from(map.keycodes_per_modifier()).max(1);
            map.keycodes.chunks(keys_in_row).position(|row| row.contains(&key))
        });
        Ok(Self { num: row.map_or(ModMask::from(0u16), |row| ModMask::from(1u16 << row)) })
    }

    fn combinations(self) -> [ModMask; 4] {
        [ModMask::from(0u16), ModMask::LOCK, self.num, self.num | ModMask::LOCK]
    }

    /// Everything that is held down apart from the locks and the buttons of the mouse.
    fn none(self) -> ModMask {
        let keys = 0xFF_u16;
        ModMask::from(keys & !u16::from(self.num | ModMask::LOCK))
    }
}

fn grab(
    link: &RustConnection,
    root: Window,
    keyboard: &Keyboard,
    locks: Locks,
    shortcut: Shortcut,
) -> Result<Keycode, PlatformError> {
    let key = keyboard.key_of(symbol(shortcut.key)).ok_or_else(|| {
        PlatformError::NotHere(format!(
            "This keyboard has no key for the shortcut {shortcut}. Choose another one."
        ))
    })?;
    for lock in locks.combinations() {
        let answer = link
            .grab_key(false, root, held(shortcut) | lock, key, GrabMode::ASYNC, GrabMode::ASYNC)
            .map_err(ReplyError::from)
            .and_then(x11rb::cookie::VoidCookie::check);
        match answer {
            Err(ReplyError::X11Error(error)) if error.error_kind == ErrorKind::Access => {
                return Err(PlatformError::ShortcutTaken(shortcut.to_string()));
            }
            answer => answer.map_err(failed("Registering a shortcut"))?,
        }
    }
    Ok(key)
}

/// What has to be held down, as X counts it. Alt and the key with the logo are where every layout has them.
fn held(shortcut: Shortcut) -> ModMask {
    [
        (shortcut.shift, ModMask::SHIFT),
        (shortcut.control, ModMask::CONTROL),
        (shortcut.alt, ModMask::M1),
        (shortcut.logo, ModMask::M4),
    ]
    .into_iter()
    .filter(|(wanted, _)| *wanted)
    .fold(ModMask::from(0u16), |all, (_, key)| all | key)
}

/// What X calls a key.
fn symbol(key: Key) -> Keysym {
    match key {
        Key::Function(number) => 0xFFBE + Keysym::from(number) - 1,
        // Letters have the numbers of small ones, as they are without Shift.
        Key::Typed(letter) => letter.to_ascii_lowercase().into(),
        Key::Named(key) => match key {
            NamedKey::Insert => 0xFF63,
            NamedKey::Delete => 0xFFFF,
            NamedKey::Home => 0xFF50,
            NamedKey::End => 0xFF57,
            NamedKey::PageUp => 0xFF55,
            NamedKey::PageDown => 0xFF56,
            NamedKey::Pause => 0xFF13,
            NamedKey::Left => 0xFF51,
            NamedKey::Up => 0xFF52,
            NamedKey::Right => 0xFF53,
            NamedKey::Down => 0xFF54,
        },
    }
}

/// Presses a shortcut as a hand would.
#[cfg(any(test, feature = "testing"))]
pub fn press(shortcut: Shortcut) -> Result<(), PlatformError> {
    let held = [
        (shortcut.shift, 0xFFE1),
        (shortcut.control, 0xFFE3),
        (shortcut.alt, 0xFFE9),
        (shortcut.logo, 0xFFEB),
    ];
    let held = held.into_iter().filter(|(wanted, _)| *wanted).map(|(_, key)| key);
    press_together(&held.chain([symbol(shortcut.key)]).collect::<Vec<_>>())
}

#[cfg(any(test, feature = "testing"))]
fn press_together(symbols: &[Keysym]) -> Result<(), PlatformError> {
    use super::keys::turn;

    let Desk { link, .. } = Desk::connect()?;
    let keyboard = Keyboard::read(&link).map_err(failed("Reading the keyboard"))?;
    let keys: Vec<_> = symbols.iter().filter_map(|&symbol| keyboard.key_of(symbol)).collect();
    keys.iter()
        .try_for_each(|&key| turn(&link, key, true))
        .and_then(|()| keys.iter().rev().try_for_each(|&key| turn(&link, key, false)))
        .map_err(failed("Pressing keys"))
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc::channel, time::Duration};

    use super::*;

    #[test]
    #[ignore = "needs a screen"]
    fn shortcuts_do_not_care_about_caps_lock_and_num_lock() {
        const CAPS_LOCK: Keysym = 0xFFE5;
        const NUM_LOCK: Keysym = 0xFF7F;
        let shortcut = "Shift+F6".parse().unwrap();
        let (tell, told) = channel();
        let (_listening, refused) = listen(vec![shortcut], move |number| tell.send(number).unwrap()).unwrap();
        assert!(refused.is_empty(), "{refused:?}");
        for lock in [CAPS_LOCK, NUM_LOCK, CAPS_LOCK, NUM_LOCK] {
            press_together(&[lock]).unwrap();
            press(shortcut).unwrap();
            assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(0));
        }
    }
}
