//! Shortened words and what they are short for: "Mr.", "Dr.", "e.g.", "btw", "&".

use super::{Mark, Near, Reading, Taught};

/// Before a name, and with or without a full stop.
const TITLES: &[(&str, &str)] = &[
    ("Mr", "Mister"),
    ("Mrs", "Missus"),
    ("Ms", "Miz"),
    ("Mx", "Mix"),
    ("Dr", "Doctor"),
    ("Prof", "Professor"),
    ("Capt", "Captain"),
    ("Lt", "Lieutenant"),
    ("Sgt", "Sergeant"),
    ("Cpl", "Corporal"),
    ("Col", "Colonel"),
    ("Gen", "General"),
    ("Rev", "Reverend"),
    ("Hon", "Honourable"),
    ("St", "Saint"),
    ("Mt", "Mount"),
    ("Ft", "Fort"),
];
/// With a full stop, wherever they stand.
const WITH_STOP: &[(&str, &str)] = &[
    ("Jr", "Junior"),
    ("Sr", "Senior"),
    ("etc", "et cetera"),
    ("vs", "versus"),
    ("approx", "approximately"),
    ("dept", "department"),
    ("Inc", "Incorporated"),
    ("Ltd", "Limited"),
    ("Bros", "Brothers"),
    ("Ave", "Avenue"),
    ("Blvd", "Boulevard"),
];
/// Before a number.
const NUMBERED: &[(&str, &str)] = &[
    ("no", "number"),
    ("nr", "number"),
    ("vol", "volume"),
    ("ch", "chapter"),
    ("ep", "episode"),
    ("pt", "part"),
    ("p", "page"),
    ("pg", "page"),
    ("lv", "level"),
    ("lvl", "level"),
    ("fig", "figure"),
];
/// Always, as nobody could say them otherwise.
const ALWAYS: &[(&str, &str)] = &[
    ("&", "and"),
    ("+", "plus"),
    ("=", "equals"),
    ("@", "at"),
    ("%", "per cent"),
    ("etc", "et cetera"),
    ("vs", "versus"),
    ("e.g", "for example"),
    ("eg", "for example"),
    ("i.e", "that is"),
    ("ie", "that is"),
    ("a.k.a", "also known as"),
    ("aka", "also known as"),
    ("p.s", "P-S"),
    ("btw", "by the way"),
    ("idk", "I don't know"),
    ("omg", "oh my god"),
    ("tbh", "to be honest"),
    ("brb", "be right back"),
    ("thx", "thanks"),
    ("pls", "please"),
    ("plz", "please"),
    ("w/", "with"),
    ("w/o", "without"),
    ("rly", "really"),
    ("ppl", "people"),
];

pub(super) fn read(near: &Near, _: &Taught) -> Option<Reading> {
    let core = near.core();
    let has_stop = near.chunks[near.at].mark == Some(Mark::Stop);
    let find = |table: &[(&str, &'static str)], is: &dyn Fn(&str) -> bool| {
        table.iter().find(|(short, _)| is(short)).map(|(_, long)| *long)
    };
    let before_name = near.next().starts_with(char::is_uppercase);
    if before_name && let Some(title) = find(TITLES, &|short| short == core) {
        return Some(Reading::text(title).owning_stop());
    }
    // "He's a doctor, Dr." and "Main St.": without a name behind it, Mr is still a mister, and St a street.
    if let Some(title) = find(&TITLES[..5], &|short| short == core) {
        return Some(Reading::text(title).owning_stop());
    }
    if core == "St" && has_stop {
        return Some(Reading::text("Street"));
    }
    if has_stop && let Some(long) = find(WITH_STOP, &|short| short == core) {
        return Some(Reading::text(long).owning_stop());
    }
    let before_number = near.next().starts_with(|sign: char| sign.is_ascii_digit());
    if before_number
        && has_stop
        && let Some(long) = find(NUMBERED, &|short| short.eq_ignore_ascii_case(core))
    {
        let long = if core.starts_with(char::is_uppercase) { capitalised(long) } else { long.to_owned() };
        return Some(Reading::text(&long).owning_stop());
    }
    let long = find(ALWAYS, &|short| short.eq_ignore_ascii_case(core))?;
    // "IE" and "EG" in capitals could be anything.
    (core.len() > 2 || !core.starts_with(char::is_uppercase)).then(|| Reading::text(long).owning_stop())
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::as_text;

    #[test]
    fn titles_and_their_full_stops_are_read() {
        for (written, said) in [
            ("Mr. Ade is late.", "Mister Ade is late."),
            ("Dr Imani, please.", "Doctor Imani, please."),
            ("St. Mary lives on Main St.", "Saint Mary lives on Main Street."),
            ("Yes, Mrs. Okoro.", "Yes, Missus Okoro."),
        ] {
            assert_eq!(as_text(written), said);
        }
    }

    #[test]
    fn a_refusal_is_no_number() {
        assert_eq!(as_text("No. 5 is alive."), "Number five is alive.");
        assert_eq!(as_text("No. I won't."), "No. I won't.");
    }

    #[test]
    fn what_nobody_could_say_is_written_out() {
        for (written, said) in [
            ("You & me", "You and me"),
            ("Fruit, e.g. apples", "Fruit, for example apples"),
            ("btw, idk", "by the way, I don't know"),
            ("cats, dogs, etc.", "cats, dogs, et cetera."),
        ] {
            assert_eq!(as_text(written), said);
        }
    }
}
