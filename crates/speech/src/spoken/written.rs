//! The parts of a line as text, for voices that read.

use super::Part;

/// Words and signs in a row.
pub(super) fn joined(parts: &[Part]) -> String {
    let mut text = String::new();
    for part in parts {
        match part {
            Part::Word(say) => {
                text.push_str(if text.is_empty() { "" } else { " " });
                text.push_str(&say.text);
                text.push_str(if say.breaks_off { "," } else { "" });
            }
            Part::Mark(mark) => text.push_str(mark.sign()),
        }
    }
    text
}

/// The whole line. Empty if there is nothing to say.
pub(crate) fn written(parts: &[Part], ends_sentence: bool) -> String {
    let mut text = joined(parts);
    if text.ends_with(char::is_alphanumeric) {
        text.push(if ends_sentence { '.' } else { ',' });
    }
    // Voices are taught with texts that begin with a capital.
    match text.chars().next() {
        Some(first) if first.is_lowercase() => {
            first.to_uppercase().chain(text.chars().skip(1)).collect::<String>()
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Taught, spoken};
    use super::*;

    fn read(line: &str, ends_sentence: bool) -> String {
        written(&spoken(line, &Taught::default()), ends_sentence)
    }

    #[test]
    fn a_line_begins_with_a_capital_and_ends_with_a_sign() {
        assert_eq!(read("...right", true), "Right.");
        assert_eq!(read("and then", false), "And then,");
        assert_eq!(read("Really?!", true), "Really?!");
        assert_eq!(read("…", true), "");
    }
}
