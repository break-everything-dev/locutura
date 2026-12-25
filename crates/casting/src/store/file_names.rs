//! File names made from titles, in any script, that every system accepts.

use crate::text::is_invisible;

/// Letters in a name. The longest letters have four bytes, and no system allows more than 255 bytes.
const LONGEST: usize = 48;

/// Names that Windows keeps for devices, whatever comes after a full stop.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

/// A name for a file or a character: "Moonlit Garden: Act II" becomes `moonlit-garden-act-ii`.
///
/// Letters of every script stay, because `月の庭` tells its reader more than a number would.
/// What has no letter at all becomes `otherwise`.
pub fn from_title(title: &str, otherwise: &str) -> String {
    let mut name = String::new();
    for letter in title.chars().flat_map(char::to_lowercase) {
        if name.chars().count() == LONGEST {
            break;
        }
        // Some small letters are two characters, the second of which is no letter: a dot over an i.
        if letter.is_alphanumeric() {
            name.push(letter);
        } else if !name.is_empty() && !name.ends_with('-') && !matches!(letter, '\'' | '’' | '\u{307}') {
            name.push('-');
        }
    }
    let name = name.trim_end_matches('-');
    match name {
        "" => otherwise.to_owned(),
        device if is_device(device) => format!("{device}-{otherwise}"),
        _ => name.to_owned(),
    }
}

/// The same name with a number, for the second and every further one. The first keeps its name.
pub fn numbered(name: &str, number: usize) -> String {
    if number < 2 { name.to_owned() } else { format!("{name}-{number}") }
}

/// Whether a file in one certain folder can have this name on every system. People name files as they
/// like, so far more is allowed than [`from_title`] would ever make.
pub fn is_safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.contains(is_invisible)
        && !is_device(name)
}

fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let port = |kind| {
        stem.strip_prefix(kind).is_some_and(|number: &str| {
            let mut digits = number.chars();
            digits.next().is_some_and(|digit| matches!(digit, '0'..='9' | '¹' | '²' | '³'))
                && digits.next().is_none()
        })
    };
    DEVICES.contains(&stem.as_str()) || port("com") || port("lpt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_in_any_script_becomes_a_name() {
        for (title, name) in [
            ("Moonlit Garden: Act II", "moonlit-garden-act-ii"),
            ("  Émile's  Café!! ", "émiles-café"),
            ("月の庭 ～夜明け～", "月の庭-夜明け"),
            ("Лунный сад", "лунный-сад"),
            ("İstanbul", "istanbul"),
            ("***", "game"),
            ("", "game"),
        ] {
            assert_eq!(from_title(title, "game"), name);
        }
    }

    #[test]
    fn a_name_is_never_a_device_a_path_or_too_long() {
        for title in ["CON", "aux", "Com1", "LPT²", "../../etc/passwd", "C:\\Windows", ".hidden", "a\0b"] {
            let name = from_title(title, "game");
            assert!(is_safe(&name), "{title} became {name}");
        }
        assert_eq!(from_title("CON", "game"), "con-game");
        let long = from_title(&"𝒳x月".repeat(200), "game");
        assert!(numbered(&long, 9999).len() < 250);
    }

    #[test]
    fn names_that_lead_elsewhere_are_not_safe() {
        for name in ["", "..", "../up", "a/b", "a\\b", "c:stream", "nul", "NUL.toml", "com3.x", "end.", " a"]
        {
            assert!(!is_safe(name), "{name:?}");
        }
        for name in ["Moonlit Garden (by Ada)", "月の庭", "console", "com", "v1.2"] {
            assert!(is_safe(name), "{name:?}");
        }
    }
}
