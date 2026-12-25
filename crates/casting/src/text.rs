//! Tidying words that come from elsewhere.

/// The text without control characters and superfluous spaces, no longer than so many letters.
///
/// Control characters are more than ugly: printed in a terminal, they are commands.
pub fn tidy(text: &str, longest: usize) -> String {
    let mut tidied = String::with_capacity(text.len().min(longest * 4));
    let words = text.split(|letter: char| letter.is_whitespace() || is_invisible(letter));
    for word in words.filter(|word| !word.is_empty()) {
        if !tidied.is_empty() {
            tidied.push(' ');
        }
        tidied.push_str(word);
    }
    match tidied.char_indices().nth(longest) {
        Some((end, _)) => tidied[..end].trim_end().to_owned(),
        None => tidied,
    }
}

/// Whether a letter is a command for a terminal or changes the direction of the text around it, so that
/// a name could look like something that it is not.
pub fn is_invisible(letter: char) -> bool {
    letter.is_control()
        || matches!(letter, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// "a", "a and b", "a, b and c".
pub fn list<S: AsRef<str>>(parts: &[S]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.as_ref().to_owned(),
        [first @ .., last] => {
            let first: Vec<&str> = first.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", first.join(", "), last.as_ref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_commands_a_terminal_survives() {
        assert_eq!(tidy("  Mira\u{1b}[31m \n Vale\u{202e} ", 40), "Mira [31m Vale");
    }

    #[test]
    fn a_text_is_cut_between_letters() {
        assert_eq!(tidy("éééé", 3), "ééé");
        assert_eq!(tidy("ab cd", 3), "ab");
    }

    #[test]
    fn a_list_reads_like_a_sentence() {
        assert_eq!(list(&["2004", "2006", "2009"]), "2004, 2006 and 2009");
        assert_eq!(list(&["2004"]), "2004");
    }
}
