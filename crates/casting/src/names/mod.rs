//! What a name tells: who else is meant by it, and whose name it is likely to be.

mod given;
mod guess;
mod introduced;
mod likeness;
mod words;

pub use guess::{is_mask, listen_to};
pub use introduced::Introductions;
pub use likeness::{Likeness, likeness};

/// The words of a text in small letters, without accents and apostrophes.
pub fn split(text: &str) -> impl Iterator<Item = String> + '_ {
    let is_letter = |letter: char| letter.is_alphanumeric();
    text.split(move |letter: char| !is_letter(letter) && !matches!(letter, '\'' | '’' | '‘'))
        .map(move |word| {
            word.chars().filter(|&l| is_letter(l)).flat_map(char::to_lowercase).map(plain).collect()
        })
        .filter(|word: &String| !word.is_empty())
}

/// How far a title is from what was searched for: 0 is the same.
pub fn distance(wanted: &str, title: &str) -> u8 {
    let plain = |text: &str| split(text).collect::<Vec<_>>().join(" ");
    let (wanted, title) = (plain(wanted), plain(title));
    if title == wanted {
        0
    } else if title.starts_with(&wanted) {
        1
    } else if title.contains(&wanted) {
        2
    } else {
        3
    }
}

/// Japanese names come in several spellings: Yuuto, Yuto and Yūto; Satou, Satoh and Sato.
fn spelling(word: &str) -> String {
    [("ou", "o"), ("oo", "o"), ("oh", "o"), ("uu", "u")]
        .iter()
        .fold(word.to_owned(), |word, (long, short)| word.replace(long, short))
}

fn plain(letter: char) -> char {
    match letter {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ì'..='ï' | 'ī' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'š' | 'ś' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        other => other,
    }
}
