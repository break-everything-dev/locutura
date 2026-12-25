//! Numbers, sizes and lists as people write them.

use serde::Serialize;

/// One of several things to choose from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// What is stored.
    pub key: String,
    /// What it is called.
    pub words: String,
}

impl Choice {
    /// Both.
    pub fn new(key: &str, words: &str) -> Self {
        Self { key: key.to_owned(), words: words.to_owned() }
    }
}

/// "1 voice", "7 voices", "no voices".
pub fn count(number: usize, thing: &str) -> String {
    match number {
        0 => format!("no {thing}s"),
        1 => format!("1 {thing}"),
        _ => format!("{number} {thing}s"),
    }
}

/// "86 MB". Thousands, not 1024s: that is what every download page shows.
pub fn size(bytes: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000_000_000, "GB"), (1_000_000, "MB"), (1_000, "kB")];
    let Some((unit, name)) = UNITS.into_iter().find(|(unit, _)| bytes >= *unit) else {
        return format!("{bytes} bytes");
    };
    let whole = bytes as f64 / unit as f64;
    if whole < 10.0 && unit > 1_000 { format!("{whole:.1} {name}") } else { format!("{whole:.0} {name}") }
}

/// "a", "a and b", "a, b and c".
pub fn list(things: &[String]) -> String {
    match things {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// "1×", "1.1×", "1.25×".
pub fn times(factor: f32) -> String {
    let rounded = format!("{factor:.2}");
    format!("{}×", rounded.trim_end_matches('0').trim_end_matches('.'))
}

/// "90 %", with the space that keeps the two together.
pub fn per_cent(share: f32) -> String {
    format!("{:.0}\u{a0}%", share * 100.0)
}

/// The first letter as a capital.
pub fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_counted() {
        assert_eq!([0, 1, 7].map(|number| count(number, "voice")), ["no voices", "1 voice", "7 voices"]);
    }

    #[test]
    fn sizes_are_short() {
        let sizes = [999, 45_000, 1_250_000, 86_400_000, 2_345_000_000].map(size);
        assert_eq!(sizes, ["999 bytes", "45 kB", "1.2 MB", "86 MB", "2.3 GB"]);
    }

    #[test]
    fn lists_end_with_and() {
        let things = ["ink", "paper", "string"].map(str::to_owned);
        assert_eq!(list(&things), "ink, paper and string");
        assert_eq!(list(&things[..2]), "ink and paper");
        assert_eq!(list(&things[..1]), "ink");
        assert_eq!(list(&[]), "");
    }

    #[test]
    fn factors_have_no_useless_zeros() {
        assert_eq!([1.0, 1.1, 1.25, 2.0].map(times), ["1×", "1.1×", "1.25×", "2×"]);
    }
}
