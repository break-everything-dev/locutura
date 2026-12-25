//! Letters that are meant as letters: 'FBI', 'plan B'.

use super::{
    ipa::known,
    phone::{Stress, Word},
};

/// How the letter is called. British voices say 'zed'.
pub(crate) fn name_of(letter: char, is_british: bool) -> Option<Word> {
    let ipa = match letter.to_ascii_lowercase() {
        'a' => "eɪ",
        'b' => "biː",
        'c' => "siː",
        'd' => "diː",
        'e' => "iː",
        'f' => "ɛf",
        'g' => "dʒiː",
        'h' => "eɪtʃ",
        'i' => "aɪ",
        'j' => "dʒeɪ",
        'k' => "keɪ",
        'l' => "ɛl",
        'm' => "ɛm",
        'n' => "ɛn",
        'o' => "oʊ",
        'p' => "piː",
        'q' => "kjuː",
        'r' => "ɑːr",
        's' => "ɛs",
        't' => "tiː",
        'u' => "juː",
        'v' => "viː",
        'w' => "ˈdʌbəljuː",
        'x' => "ɛks",
        'y' => "waɪ",
        'z' if is_british => "zɛd",
        'z' => "ziː",
        _ => return None,
    };
    Some(known(ipa))
}

/// The names of several letters, as one word with the weight on the last, as people say them.
pub(crate) fn spelt_out(letters: &str, is_british: bool) -> Word {
    let names: Vec<Word> = letters.chars().filter_map(|letter| name_of(letter, is_british)).collect();
    let last = names.len().saturating_sub(1);
    let weighed = names.into_iter().enumerate().flat_map(|(at, mut name)| {
        for phone in &mut name {
            if at != last && phone.stress == Stress::Main {
                phone.stress = Stress::Lesser;
            }
        }
        name
    });
    weighed.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    #[test]
    fn the_last_letter_is_the_heaviest() {
        assert_eq!(written(&spelt_out("FBI", false)), "ˌɛfbˌiːˈaɪ");
        assert_eq!(written(&spelt_out("z", true)), "zˈɛd");
    }
}
