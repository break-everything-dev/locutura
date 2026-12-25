//! Whatever has figures in it: "3:45", "$5.50", "2nd", "1999", "10km", "50%", "7/10", "Lv5".

use super::{
    Mark, Near, Reading, Say, Taught,
    numbers::{amount, cardinal, digits, ordinal, plural, year},
};
use crate::sounds::letters::spelt_out;

/// What is measured, for one and for many. Those in the first list also stand alone behind a number: "5 km".
const UNITS: &[(&str, &str, &str)] = &[
    ("km", "kilometre", "kilometres"),
    ("cm", "centimetre", "centimetres"),
    ("mm", "millimetre", "millimetres"),
    ("kg", "kilogram", "kilograms"),
    ("lb", "pound", "pounds"),
    ("lbs", "pound", "pounds"),
    ("oz", "ounce", "ounces"),
    ("ft", "foot", "feet"),
    ("mph", "mile an hour", "miles an hour"),
    ("km/h", "kilometre an hour", "kilometres an hour"),
    ("kph", "kilometre an hour", "kilometres an hour"),
    ("hrs", "hour", "hours"),
    ("hr", "hour", "hours"),
    ("min", "minute", "minutes"),
    ("mins", "minute", "minutes"),
    ("sec", "second", "seconds"),
    ("secs", "second", "seconds"),
    ("°", "degree", "degrees"),
    ("°c", "degree Celsius", "degrees Celsius"),
    ("°f", "degree Fahrenheit", "degrees Fahrenheit"),
    ("%", "per cent", "per cent"),
    ("yen", "yen", "yen"),
];
const GLUED_UNITS: &[(&str, &str, &str)] = &[
    ("m", "metre", "metres"),
    ("g", "gram", "grams"),
    ("h", "hour", "hours"),
    ("s", "second", "seconds"),
    ("k", "thousand", "thousand"),
    ("x", "times", "times"),
    ("'", "foot", "feet"),
    ("円", "yen", "yen"),
    ("€", "euro", "euros"),
    ("$", "dollar", "dollars"),
    ("£", "pound", "pounds"),
    ("¥", "yen", "yen"),
];
/// For one, for many, and what a hundredth is called.
const MONEY: &[(char, &str, &str, &str)] = &[
    ('$', "dollar", "dollars", "cents"),
    ('€', "euro", "euros", "cents"),
    ('£', "pound", "pounds", "pence"),
    ('¥', "yen", "yen", ""),
];
/// Before one of these stands a year and no amount.
const BEFORE_YEARS: [&str; 14] = [
    "in", "since", "of", "by", "until", "till", "from", "year", "around", "before", "after", "spring",
    "summer", "winter",
];

pub(super) fn read(near: &Near, _: &Taught) -> Option<Reading> {
    let core = near.core();
    if !core.contains(|sign: char| sign.is_ascii_digit()) {
        return None;
    }
    let rules = [money, clock, share, range, counted, with_unit, year_or_amount];
    let read = |core: &str| rules.into_iter().find_map(|rule| rule(core, near));
    if let Some(positive) = core.strip_prefix('-') {
        let mut reading = read(positive)?;
        reading.parts.insert(0, super::Part::Word(Say::plain("minus")));
        return Some(reading);
    }
    read(core)
}

fn money(core: &str, near: &Near) -> Option<Reading> {
    let (_, one, many, small) = MONEY.iter().find(|(sign, ..)| core.starts_with(*sign))?;
    let figures = number(&core[core.chars().next()?.len_utf8()..])?;
    if let Some(scale) = ["thousand", "million", "billion"].into_iter().find(|scale| *scale == near.after()) {
        return Some(Reading::text(&format!("{} {scale} {many}", amount(figures))).also(1));
    }
    let (whole, rest) = figures.split_once('.').unwrap_or((figures, ""));
    let name = if whole == "1" { one } else { many };
    Some(Reading::text(&match rest {
        "" | "0" | "00" => format!("{} {name}", amount(whole)),
        _ if rest.len() == 2 && whole == "0" => format!("{} {small}", amount(rest.trim_start_matches('0'))),
        _ if rest.len() == 2 => {
            format!("{} {name} and {} {small}", amount(whole), amount(rest.trim_start_matches('0')))
        }
        _ => format!("{} {many}", amount(figures)),
    }))
}

/// "3:45", "7pm", "7 p.m.", "10:30 AM".
fn clock(core: &str, near: &Near) -> Option<Reading> {
    let lowered = core.to_lowercase();
    let half_of = |text: &str| match text.to_lowercase().replace('.', "").as_str() {
        "am" => Some("AM"),
        "pm" => Some("PM"),
        _ => None,
    };
    let glued =
        lowered.find(|sign: char| sign.is_alphabetic()).and_then(|at| Some((at, half_of(&lowered[at..])?)));
    let (time, half, also) = match glued {
        Some((at, half)) => (&core[..at], Some(half), 0),
        None => (core, half_of(near.after()), 1),
    };
    let (hours, minutes) = time.split_once(':').unwrap_or((time, ""));
    let (hour, minute) = (hours.parse::<u64>().ok()?, minutes.parse::<u64>().ok());
    if hour > 24
        || minute.is_some_and(|minute| minute > 59 || minutes.len() != 2)
        || !minutes.is_empty() && minute.is_none()
    {
        return None;
    }
    let said = match minute {
        None if half.is_none() => return None,
        None => cardinal(hour),
        Some(0) if half.is_some() => cardinal(hour),
        Some(0) if (1..=12).contains(&hour) => format!("{} o'clock", cardinal(hour)),
        Some(0) => format!("{} hundred", cardinal(hour)),
        Some(minute @ 1..10) => format!("{} oh {}", cardinal(hour), cardinal(minute)),
        Some(minute) => format!("{} {}", cardinal(hour), cardinal(minute)),
    };
    let mut reading = Reading::text(&said);
    if let Some(half) = half {
        let name = Say::sounding(
            half.chars().map(String::from).collect::<Vec<_>>().join("-"),
            spelt_out(half, false),
        );
        reading.parts.push(super::Part::Word(name));
        // The full stop of "p.m." is its own.
        reading = reading.also(also).owning_stop();
    }
    Some(reading)
}

/// "1/2" is a half, "24/7" is twenty-four seven, "7/10" seven out of ten.
fn share(core: &str, _: &Near) -> Option<Reading> {
    let (part, whole) = core.split_once('/')?;
    let (part, whole) = (part.parse::<u64>().ok()?, whole.parse::<u64>().ok()?);
    Some(Reading::text(&match (part, whole) {
        (1, 2) => "one half".to_owned(),
        (1, 4) => "one quarter".to_owned(),
        (_, 4) if part < 4 => format!("{} quarters", cardinal(part)),
        (1, 3 | 5..=9) => format!("one {}", ordinal(whole)),
        (_, 3 | 5..=9) if part < whole => format!("{} {}", cardinal(part), plural(&ordinal(whole))),
        _ if part <= whole => format!("{} out of {}", cardinal(part), cardinal(whole)),
        _ => format!("{} {}", cardinal(part), cardinal(whole)),
    }))
}

/// "3-5" and "3-2".
fn range(core: &str, _: &Near) -> Option<Reading> {
    let (from, to) = core.split_once('-')?;
    let (from, to) = (number(from)?, number(to)?);
    // Telephone numbers and dates are read figure by figure.
    let is_code = from.len() > 2 && to.len() > 2 && !(is_year(from) && is_year(to));
    Some(Reading::text(&if is_code {
        format!("{} {}", digits(from), digits(to))
    } else if is_year(from) && is_year(to) {
        format!("{} to {}", year(from.parse().ok()?), year(to.parse().ok()?))
    } else {
        format!("{} to {}", amount(from), amount(to))
    }))
}

/// "2nd", "#5", "+3", "1980s", "x3".
fn counted(core: &str, _: &Near) -> Option<Reading> {
    let lowered = core.to_lowercase();
    for ending in ["st", "nd", "rd", "th"] {
        if let Some(number) =
            lowered.strip_suffix(ending).and_then(|number| number.replace(',', "").parse().ok())
        {
            return Some(Reading::text(&ordinal(number)));
        }
    }
    if let Some(figures) = core.strip_prefix('#').and_then(number) {
        return Some(Reading::text(&format!("number {}", amount(figures))));
    }
    if let Some(figures) = core.strip_prefix('+').and_then(number) {
        return Some(Reading::text(&format!("plus {}", amount(figures))));
    }
    if let Some(figures) = lowered.strip_prefix('x').and_then(number) {
        return Some(Reading::text(&format!("times {}", amount(figures))));
    }
    let decade =
        lowered.trim_start_matches('\'').strip_suffix('s').map(|figures| figures.trim_end_matches('\''))?;
    let number = decade.parse::<u64>().ok().filter(|number| decade.ends_with('0') && *number > 10)?;
    let is_century = (1100..2100).contains(&number);
    (is_century || number < 100)
        .then(|| Reading::text(&plural(&if is_century { year(number) } else { cardinal(number) })))
}

/// "10km", "5 km", "50%", "3kg".
fn with_unit(core: &str, near: &Near) -> Option<Reading> {
    let cut = core.rfind(|sign: char| sign.is_ascii_digit())? + 1;
    let (figures, unit) = (number(&core[..cut])?, core[cut..].to_lowercase());
    let find = |tables: &[&[(&str, &'static str, &'static str)]], unit: &str| {
        tables
            .iter()
            .flat_map(|table| table.iter())
            .find(|(short, ..)| *short == unit)
            .map(|unit| (unit.1, unit.2))
    };
    let (also, (one, many)) = if unit.is_empty() {
        (1, find(&[UNITS], &near.after().to_lowercase())?)
    } else {
        (0, find(&[UNITS, GLUED_UNITS], &unit)?)
    };
    let name = if figures == "1" { one } else { many };
    let owns_stop = also == 1 && near.chunks.get(near.at + 1).and_then(|unit| unit.mark) == Some(Mark::Stop);
    let reading = Reading::text(&format!("{} {name}", amount(figures))).also(also);
    // "5 min." is short for minutes, but "5 km." ends a sentence.
    Some(if owns_stop && near.after().ends_with(['n', 'r', 'c']) { reading.owning_stop() } else { reading })
}

fn year_or_amount(core: &str, near: &Near) -> Option<Reading> {
    let figures = number(core)?;
    let is_plain = !figures.contains([',', '.']);
    let before = near.before().to_lowercase();
    let means_year = figures.starts_with('1') || BEFORE_YEARS.contains(&before.as_str());
    if is_plain && is_year(figures) && means_year {
        return Some(Reading::text(&year(figures.parse().ok()?)));
    }
    Some(Reading::text(&amount(figures)))
}

fn is_year(figures: &str) -> bool {
    figures.len() == 4 && figures.parse().is_ok_and(|number: u32| (1100..2100).contains(&number))
}

/// The text itself if it is nothing but a number.
fn number(text: &str) -> Option<&str> {
    let is_number = text.starts_with(|sign: char| sign.is_ascii_digit())
        && text.ends_with(|sign: char| sign.is_ascii_digit())
        && text.chars().all(|sign| sign.is_ascii_digit() || sign == ',' || sign == '.')
        && text.matches('.').count() < 2;
    is_number.then_some(text)
}

/// Letters and figures in one word: "B2", "3D", "Lv5", "R2D2".
pub(super) fn mixed(word: &str) -> Vec<Say> {
    let signs: Vec<char> = word.chars().collect();
    let kind = |sign: char| (sign.is_ascii_digit(), sign.is_alphabetic());
    let mut says = Vec::new();
    for row in signs.chunk_by(|a, b| kind(*a) == kind(*b)) {
        let text: String = row.iter().collect();
        if row[0].is_ascii_digit() {
            says.extend(amount(&text).split(' ').map(Say::plain));
        } else if text.eq_ignore_ascii_case("lv") || text.eq_ignore_ascii_case("lvl") {
            says.push(Say::plain("level"));
        } else if row.len() < 3 && row[0].is_alphabetic() && text.chars().all(char::is_uppercase)
            || row.len() == 1
        {
            let letters = row.iter().map(char::to_string).collect::<Vec<_>>().join("-");
            says.extend(row[0].is_alphabetic().then(|| Say::sounding(letters, spelt_out(&text, false))));
        } else if row[0].is_alphabetic() {
            says.extend(super::word(&text, &Taught::default()));
        }
    }
    says
}

#[cfg(test)]
mod tests {
    use super::super::as_text;

    fn all(cases: &[(&str, &str)]) {
        for (written, said) in cases {
            assert_eq!(as_text(written), *said, "{written}");
        }
    }

    #[test]
    fn times_and_dates_are_read() {
        all(&[
            ("It's 3:45.", "It's three forty-five."),
            ("At 7:05 PM, sharp", "At seven oh five P-M, sharp"),
            ("Come at 7pm!", "Come at seven P-M!"),
            ("until 9:00", "until nine o'clock"),
            ("In 1999, we met.", "In nineteen ninety-nine, we met."),
            ("the 1980s", "the nineteen eighties"),
            ("May 21st", "May twenty-first"),
        ]);
    }

    #[test]
    fn money_and_measures_are_read() {
        all(&[
            ("That's $5.50!", "That's five dollars and fifty cents!"),
            ("¥500", "five hundred yen"),
            ("$2 million.", "two million dollars."),
            ("£1", "one pound"),
            ("10km away", "ten kilometres away"),
            ("5 km.", "five kilometres."),
            ("100% sure", "one hundred per cent sure"),
            ("It's -5°C.", "It's minus five degrees Celsius."),
        ]);
    }

    #[test]
    fn shares_scores_and_codes_are_read() {
        all(&[
            ("1/2", "one half"),
            ("24/7", "twenty-four seven"),
            ("7/10", "seven out of ten"),
            ("3-5 days", "three to five days"),
            ("We're #1!", "We're number one!"),
            ("Room 007", "Room zero zero seven"),
            ("Lv5", "level five"),
            ("a 3D film", "a three D film"),
            ("1,234 people", "one thousand two hundred and thirty-four people"),
        ]);
    }
}
