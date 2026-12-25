//! The notation of Kokoro and of the voices that learnt from it, Chotu among them.

use super::{
    accent::Accent,
    phone::{Phone, Stress},
};

/// Writes one word.
pub(crate) fn write(word: &[Phone], accent: Accent, into: &mut String) {
    for (at, phone) in word.iter().enumerate() {
        into.push_str(match phone.stress {
            Stress::Main => "ˈ",
            Stress::Lesser => "ˌ",
            Stress::None => "",
        });
        into.push_str(sign(word, at, accent));
    }
}

fn sign(word: &[Phone], at: usize, accent: Accent) -> &'static str {
    let is_british = accent == Accent::British;
    match word[at].sound {
        // The article, and the endings of 'little' and 'button'.
        "ə" if word.len() == 1 => "ɐ",
        "ə" if at > 0 && at + 2 == word.len() && matches!(word[at + 1].sound, "l" | "n") => "ᵊ",
        "t" if !is_british && is_flapped(word, at) => "T",
        "eɪ" => "A",
        "aɪ" => "I",
        "aʊ" => "W",
        "ɔɪ" => "Y",
        "tʃ" => "ʧ",
        "dʒ" => "ʤ",
        "r" => "ɹ",
        "x" => "k",
        "ɒ̃" => "ɑ",
        "æ̃" => "æ",
        "oʊ" if is_british => "Q",
        "æ" if is_british => "a",
        "ɛə" if is_british => "ɛː",
        "u" if is_british => "uː",
        "oʊ" => "O",
        "iː" if !is_british => "i",
        "uː" if !is_british => "u",
        "ɑː" | "ɒ" if !is_british => "ɑ",
        "ɔː" if !is_british => "ɔ",
        "ɜː" if !is_british => "ɜ",
        "ɛə" => "ɛ",
        "ɪə" if !is_british => "ɪ",
        "ʊə" if !is_british => "ʊ",
        same => same,
    }
}

/// Whether an American says this t like the one in 'water'.
fn is_flapped(word: &[Phone], at: usize) -> bool {
    let (Some(before), Some(after)) = (at.checked_sub(1).map(|at| word[at]), word.get(at + 1)) else {
        return false;
    };
    after.is_vowel() && after.stress == Stress::None && (before.is_vowel() || before.sound == "r")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::{accent::accented, ipa::known};

    fn noted(ipa: &str, accent: Accent) -> String {
        let mut text = String::new();
        write(&accented(&known(ipa), None, accent), accent, &mut text);
        text
    }

    #[test]
    fn each_accent_has_signs_of_its_own() {
        assert_eq!(noted("ˈwɔːtər", Accent::American), "wˈɔTəɹ");
        assert_eq!(noted("ˈwɔːtər", Accent::British), "wˈɔːtə");
        assert_eq!(noted("ˈlɪtəl", Accent::American), "lˈɪTᵊl");
        assert_eq!(noted("hoʊm", Accent::British), "hˈQm");
        assert_eq!(noted("ðɛər", Accent::British), "ðˈɛː");
    }
}
