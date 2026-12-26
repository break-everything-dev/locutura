use std::collections::HashMap;

use locutura_core::{Fact, Gender};

use super::{guess::documented, split, words::TITLES};

/// What people call each other. "I was told to ask for a Mr. Harrow" says more about Harrow than the plate
/// with his name does, and it is often said before he comes in.
#[derive(Debug, Default)]
pub struct Introductions(HashMap<String, Introduced>);

#[derive(Debug, Clone, PartialEq)]
enum Introduced {
    As(Gender, String),
    /// There is a Mr. Harrow and a Mrs. Harrow.
    Both,
}

impl Introductions {
    /// Listens to what somebody says.
    pub fn listen(&mut self, text: &str) {
        let is_capital = |word: &str| word.starts_with(char::is_uppercase);
        let words: Vec<&str> = text.split_whitespace().collect();
        for (title, name) in words.iter().zip(words.iter().skip(1)) {
            let bare = title.trim_matches(|sign: char| !sign.is_alphanumeric());
            // "Mother. Harrow is here": only the short forms have a full stop that ends nothing.
            let ends = title.ends_with(['.', ',', '!', '?', '…']) && !["Mr", "Mrs", "Ms"].contains(&bare);
            if ends || !is_capital(bare) || !is_capital(name) {
                continue;
            }
            let title = bare.to_lowercase();
            let Some((_, gender)) = TITLES.iter().find(|(known, _)| *known == title) else { continue };
            let Some(name) = split(name).next().filter(|_| *gender != Gender::Unknown) else { continue };
            // Mr. Harrow's house is his as well.
            let name = name.strip_suffix('s').filter(|_| words_of_others(text, &name)).unwrap_or(&name);
            let introduced = Introduced::As(*gender, bare.to_owned());
            self.0
                .entry(name.to_owned())
                .and_modify(|known| {
                    if !matches!(known, Introduced::As(before, _) if before == gender) {
                        *known = Introduced::Both;
                    }
                })
                .or_insert(introduced);
        }
    }

    /// What has been said about somebody with this name.
    pub fn of(&self, name: &str) -> Option<Fact<Gender>> {
        let known = split(name).find_map(|word| self.0.get(&word))?;
        let Introduced::As(gender, title) = known else { return None };
        Some(documented(*gender, format!("Somebody in the game says ‘{title}’ to that name.")))
    }
}

/// Whether the name has an apostrophe before its last letter in the text.
fn words_of_others(text: &str, name: &str) -> bool {
    let text = text.to_lowercase().replace('’', "'");
    name.strip_suffix('s').is_some_and(|name| text.contains(&format!("{name}'s")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gender_of(name: &str, texts: &[&str]) -> Option<Gender> {
        let mut known = Introductions::default();
        for text in texts {
            known.listen(text);
        }
        known.of(name).map(|fact| fact.value)
    }

    #[test]
    fn a_title_before_a_name_says_who_that_is() {
        for (text, gender) in [
            ("I was told to ask for a Mr. Harrow.", Gender::Male),
            ("Is that Aunt Harrow?", Gender::Female),
            ("Mrs Harrow's coat!", Gender::Female),
        ] {
            assert_eq!(gender_of("Harrow", &[text]), Some(gender), "{text}");
        }
    }

    #[test]
    fn nothing_is_made_up() {
        for text in ["I miss Harrow.", "Dr. Harrow is here.", "Yes, Father. Harrow has come.", "Harrow!"] {
            assert_eq!(gender_of("Harrow", &[text]), None, "{text}");
        }
        assert_eq!(gender_of("Harrow", &["Mr. Harrow and", "Mrs. Harrow"]), None, "it may be either");
        assert_eq!(gender_of("Juno", &["Mr. Harrow"]), None);
    }
}
