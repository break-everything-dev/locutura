//! Numbers as English words.

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] =
    ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: [(u64, &str); 4] =
    [(1_000_000_000_000, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand")];
/// More digits than that are a code, not an amount.
const MOST_DIGITS: usize = 15;

/// 1066 is "one thousand and sixty-six".
pub(super) fn cardinal(number: u64) -> String {
    if number < 20 {
        return ONES[number as usize].to_owned();
    }
    if number < 100 {
        let (tens, ones) = (TENS[number as usize / 10], number % 10);
        return if ones == 0 { tens.to_owned() } else { format!("{tens}-{}", ONES[ones as usize]) };
    }
    if number < 1000 {
        let (hundreds, rest) = (ONES[number as usize / 100], number % 100);
        return if rest == 0 {
            format!("{hundreds} hundred")
        } else {
            format!("{hundreds} hundred and {}", cardinal(rest))
        };
    }
    let mut words = Vec::new();
    let mut rest = number;
    for (scale, name) in SCALES {
        if rest >= scale {
            words.push(format!("{} {name}", cardinal(rest / scale)));
            rest %= scale;
        }
    }
    match rest {
        0 => {}
        1..100 => words.push(format!("and {}", cardinal(rest))),
        _ => words.push(cardinal(rest)),
    }
    words.join(" ")
}

/// 21 is "twenty-first".
pub(super) fn ordinal(number: u64) -> String {
    let words = cardinal(number);
    let cut = words.rfind(['-', ' ']).map_or(0, |at| at + 1);
    let (head, last) = words.split_at(cut);
    let last = match last {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        _ => match last.strip_suffix('y') {
            Some(stem) => format!("{stem}ieth"),
            None => format!("{last}th"),
        },
    };
    format!("{head}{last}")
}

/// 1905 is "nineteen oh five" and 1900 "nineteen hundred".
pub(super) fn year(number: u64) -> String {
    let (century, rest) = (number / 100, number % 100);
    if century % 10 == 0 && rest < 10 {
        return cardinal(number);
    }
    match rest {
        0 => format!("{} hundred", cardinal(century)),
        1..10 => format!("{} oh {}", cardinal(century), cardinal(rest)),
        _ => format!("{} {}", cardinal(century), cardinal(rest)),
    }
}

/// 007 is "zero zero seven".
pub(super) fn digits(text: &str) -> String {
    let named = text.chars().filter_map(|digit| digit.to_digit(10)).map(|digit| ONES[digit as usize]);
    named.collect::<Vec<_>>().join(" ")
}

/// A row of digits, with or without commas and with or without a fraction.
pub(super) fn amount(text: &str) -> String {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let bare = whole.replace(',', "");
    let is_code = bare.len() > MOST_DIGITS || bare.len() > 1 && bare.starts_with('0');
    let words = match bare.parse() {
        Ok(number) if !is_code => cardinal(number),
        _ => digits(&bare),
    };
    if fraction.is_empty() { words } else { format!("{words} point {}", digits(fraction)).trim().to_owned() }
}

/// Several of them: "nineties", "hundreds", "sixes".
pub(super) fn plural(word: &str) -> String {
    match word.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None if word.ends_with('x') => format!("{word}es"),
        None => format!("{word}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_said_as_people_say_them() {
        assert_eq!(cardinal(0), "zero");
        assert_eq!(cardinal(1066), "one thousand and sixty-six");
        assert_eq!(cardinal(2_500_312), "two million five hundred thousand three hundred and twelve");
        assert_eq!((ordinal(21).as_str(), ordinal(30).as_str()), ("twenty-first", "thirtieth"));
        assert_eq!(
            (ordinal(100).as_str(), ordinal(112).as_str()),
            ("one hundredth", "one hundred and twelfth")
        );
    }

    #[test]
    fn years_are_no_amounts() {
        assert_eq!(year(1999), "nineteen ninety-nine");
        assert_eq!(year(1905), "nineteen oh five");
        assert_eq!(year(2004), "two thousand and four");
        assert_eq!(year(2026), "twenty twenty-six");
    }

    #[test]
    fn codes_are_said_digit_by_digit() {
        assert_eq!(amount("007"), "zero zero seven");
        assert_eq!(amount("3.14"), "three point one four");
        assert_eq!(amount("10,000"), "ten thousand");
        assert_eq!(amount("12345678901234567890").split(' ').count(), 20);
    }
}
