use std::{fmt, str::FromStr};

use thiserror::Error;

/// A key, and what has to be held down with it. Written like `Shift+F1` or `Ctrl+Alt+R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub(crate) shift: bool,
    pub(crate) control: bool,
    pub(crate) alt: bool,
    /// The key with the logo of the system.
    pub(crate) logo: bool,
    pub(crate) key: Key,
}

/// The keys that a shortcut can have. Those that people type text with need something held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// F1 to F24.
    Function(u8),
    /// A to Z and 0 to 9, as a capital letter in ASCII.
    Typed(u8),
    /// One that has a name.
    Named(NamedKey),
}

/// Keys with a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NamedKey {
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Pause,
    Left,
    Right,
    Up,
    Down,
}

/// Why something is not a shortcut, as a sentence for whoever has written it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ShortcutError {
    /// There is no key in it.
    #[error("“{0}” has no key in it. Write a shortcut like Shift+F1.")]
    NoKey(String),
    /// The last part is not a key that we know.
    #[error(
        "“{0}” is not a key for a shortcut. Take F1 to F24, a letter, a digit, an arrow (Left, Right, Up, Down) \
         or one of Insert, Delete, Home, End, PageUp, PageDown and Pause."
    )]
    UnknownKey(String),
    /// Something before the last part cannot be held down.
    #[error("“{0}” cannot be held down in a shortcut. Take Shift, Ctrl, Alt or Win, and a key after them.")]
    UnknownHeld(String),
    /// The game would lose a key that it needs.
    #[error(
        "“{0}” would take a key away that people type with. Hold Ctrl, Alt or Win as well, or take a key like F1."
    )]
    Typing(String),
}

const NAMED: [(&str, NamedKey); 11] = [
    ("Insert", NamedKey::Insert),
    ("Delete", NamedKey::Delete),
    ("Home", NamedKey::Home),
    ("End", NamedKey::End),
    ("PageUp", NamedKey::PageUp),
    ("PageDown", NamedKey::PageDown),
    ("Pause", NamedKey::Pause),
    ("Left", NamedKey::Left),
    ("Right", NamedKey::Right),
    ("Up", NamedKey::Up),
    ("Down", NamedKey::Down),
];

impl FromStr for Shortcut {
    type Err = ShortcutError;

    fn from_str(text: &str) -> Result<Self, ShortcutError> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = parts.pop().unwrap_or_default();
        if key.is_empty() {
            return Err(ShortcutError::NoKey(text.trim().to_owned()));
        }
        let mut shortcut = Self {
            shift: false,
            control: false,
            alt: false,
            logo: false,
            key: Key::from_name(key).ok_or_else(|| {
                // Somebody who has written “Shift+Alt” has not forgotten how keys are called.
                match held(key) {
                    Some(_) => ShortcutError::NoKey(text.trim().to_owned()),
                    None => ShortcutError::UnknownKey(key.to_owned()),
                }
            })?,
        };
        for part in parts {
            match held(part).ok_or_else(|| ShortcutError::UnknownHeld(part.to_owned()))? {
                Held::Shift => shortcut.shift = true,
                Held::Control => shortcut.control = true,
                Held::Alt => shortcut.alt = true,
                Held::Logo => shortcut.logo = true,
            }
        }
        let typing =
            matches!(shortcut.key, Key::Typed(_)) && !(shortcut.control || shortcut.alt || shortcut.logo);
        if typing { Err(ShortcutError::Typing(shortcut.to_string())) } else { Ok(shortcut) }
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in
            [(self.control, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.logo, "Win")]
        {
            if held {
                write!(to, "{name}+")?;
            }
        }
        match self.key {
            Key::Function(number) => write!(to, "F{number}"),
            Key::Typed(letter) => write!(to, "{}", char::from(letter)),
            Key::Named(key) => {
                let name = NAMED.iter().find(|(_, named)| *named == key).map_or("", |(name, _)| name);
                to.write_str(name)
            }
        }
    }
}

enum Held {
    Shift,
    Control,
    Alt,
    Logo,
}

fn held(name: &str) -> Option<Held> {
    Some(match name.to_ascii_lowercase().as_str() {
        "shift" => Held::Shift,
        "ctrl" | "control" => Held::Control,
        "alt" => Held::Alt,
        "win" | "windows" | "super" | "meta" => Held::Logo,
        _ => return None,
    })
}

impl Key {
    fn from_name(name: &str) -> Option<Self> {
        if let [letter] = name.as_bytes()
            && letter.is_ascii_alphanumeric()
        {
            return Some(Self::Typed(letter.to_ascii_uppercase()));
        }
        if let Some(number) = name.strip_prefix(['F', 'f'])
            && let Ok(number @ 1..=24) = number.parse()
        {
            return Some(Self::Function(number));
        }
        NAMED.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|&(_, key)| Self::Named(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<String, String> {
        text.parse::<Shortcut>().map(|shortcut| shortcut.to_string()).map_err(|why| why.to_string())
    }

    #[test]
    fn a_shortcut_is_read_however_it_is_written() {
        assert_eq!(read("Shift+F1").as_deref(), Ok("Shift+F1"));
        assert_eq!(read(" shift + f12 ").as_deref(), Ok("Shift+F12"));
        assert_eq!(read("alt+control+r").as_deref(), Ok("Ctrl+Alt+R"));
        assert_eq!(read("Super+pagedown").as_deref(), Ok("Win+PageDown"));
        assert_eq!(read("F9").as_deref(), Ok("F9"));
    }

    #[test]
    fn all_the_usual_shortcuts_are_shortcuts() {
        let usual = locutura_core::Shortcuts::default();
        let all =
            [usual.panel, usual.pause, usual.repeat, usual.skip, usual.slower, usual.faster, usual.describe];
        for shortcut in all {
            assert_eq!(read(&shortcut).as_ref(), Ok(&shortcut));
        }
    }

    #[test]
    fn mistakes_are_named() {
        assert!(read("Shfit+F1").unwrap_err().contains("“Shfit”"));
        assert!(read("Shift+F25").unwrap_err().contains("“F25”"));
        assert!(read("Shift+").unwrap_err().contains("no key"));
        assert!(read("Shift+Alt").unwrap_err().contains("no key"));
        assert!(read("").unwrap_err().contains("Shift+F1"));
    }

    #[test]
    fn keys_that_people_type_with_stay_with_the_game() {
        assert!(read("R").unwrap_err().contains("“R”"));
        assert!(read("Shift+R").unwrap_err().contains("“Shift+R”"));
        assert!(read("Ctrl+R").is_ok());
    }
}
