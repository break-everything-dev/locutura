//! Shortcuts, written down as they are pressed.

/// Qt's numbers for keys that are only held down with others.
const HELD: [i32; 7] =
    [0x0100_0020, 0x0100_0021, 0x0100_0022, 0x0100_0023, 0x0100_1103, 0x0100_0053, 0x0100_0054];
const SHIFT: i32 = 0x0200_0000;
const CONTROL: i32 = 0x0400_0000;
const ALT: i32 = 0x0800_0000;
const META: i32 = 0x1000_0000;

const F1: i32 = 0x0100_0030;
const F24: i32 = F1 + 23;

/// What came of pressing keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pressed {
    /// Only Shift or the like so far: go on listening.
    NotYet,
    /// A shortcut that can be used.
    Taken(String),
    /// One that would do harm, and why.
    Refused(&'static str),
}

/// The shortcut that Qt's key event stands for.
pub fn pressed(key: i32, modifiers: i32) -> Pressed {
    if HELD.contains(&key) {
        return Pressed::NotYet;
    }
    let Some(name) = name(key) else {
        return Pressed::Refused("This key has no name that games and keyboards agree on. Take another one.");
    };
    let held: Vec<&str> = [(CONTROL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Win")]
        .into_iter()
        .filter(|(bit, _)| modifiers & bit != 0)
        .map(|(_, name)| name)
        .collect();
    let function_key = (F1..=F24).contains(&key);
    if modifiers & CONTROL != 0 {
        return Pressed::Refused("Ctrl skips text in most visual novels. Take Shift, or Alt, instead.");
    }
    if !function_key && !held.iter().any(|name| *name != "Shift") {
        return Pressed::Refused(
            "On its own the game needs this key. Take a function key, or hold Alt as well.",
        );
    }
    Pressed::Taken(held.into_iter().map(str::to_owned).chain([name]).collect::<Vec<_>>().join("+"))
}

/// The names under which the reader takes keys.
fn name(key: i32) -> Option<String> {
    if (F1..=F24).contains(&key) {
        return Some(format!("F{}", key - F1 + 1));
    }
    let named = match key {
        0x0100_0006 => "Insert",
        0x0100_0007 => "Delete",
        0x0100_0008 => "Pause",
        0x0100_0010 => "Home",
        0x0100_0011 => "End",
        0x0100_0012 => "Left",
        0x0100_0013 => "Up",
        0x0100_0014 => "Right",
        0x0100_0015 => "Down",
        0x0100_0016 => "PageUp",
        0x0100_0017 => "PageDown",
        _ => {
            let letter = u8::try_from(key).ok().map(char::from)?;
            return (letter.is_ascii_uppercase() || letter.is_ascii_digit()).then(|| letter.to_string());
        }
    };
    Some(named.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_written_as_it_is_pressed() {
        assert_eq!(pressed(0x0100_0020, SHIFT), Pressed::NotYet);
        assert_eq!(pressed(F1, SHIFT), Pressed::Taken("Shift+F1".into()));
        assert_eq!(pressed(F1 + 8, 0), Pressed::Taken("F9".into()));
        assert_eq!(pressed(i32::from(b'R'), ALT | SHIFT), Pressed::Taken("Alt+Shift+R".into()));
    }

    #[test]
    fn keys_that_the_game_needs_are_refused_with_a_reason() {
        assert!(matches!(pressed(i32::from(b'R'), 0), Pressed::Refused(why) if why.contains("the game")));
        assert!(matches!(pressed(0x20, ALT), Pressed::Refused(_)), "Alt and Space belong to the system");
        assert!(matches!(pressed(F1, CONTROL), Pressed::Refused(why) if why.contains("skips text")));
    }

    #[test]
    fn a_key_without_a_name_is_refused() {
        assert!(matches!(pressed(0x0100_ffff, SHIFT), Pressed::Refused(_)));
    }
}
