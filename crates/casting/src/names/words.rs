//! Words that stand for a person or in front of a name.

use locutura_core::{AgeGroup, Gender};

use super::spelling;
use AgeGroup::{Child, Middle, Old, Teen, Young};
use Gender::{Female, Male, Unknown};

/// Words before or after a name that do not belong to it, and for whom they are used.
pub const TITLES: [(&str, Gender); 32] = [
    ("mr", Male),
    ("mister", Male),
    ("sir", Male),
    ("lord", Male),
    ("master", Male),
    ("king", Male),
    ("prince", Male),
    ("father", Male),
    ("uncle", Male),
    ("kun", Male),
    ("mrs", Female),
    ("ms", Female),
    ("miss", Female),
    ("lady", Female),
    ("madam", Female),
    ("queen", Female),
    ("princess", Female),
    ("sister", Female),
    ("aunt", Female),
    ("dr", Unknown),
    ("doctor", Unknown),
    ("prof", Unknown),
    ("professor", Unknown),
    ("captain", Unknown),
    ("officer", Unknown),
    ("san", Unknown),
    ("sama", Unknown),
    ("chan", Unknown),
    ("tan", Unknown),
    ("sensei", Unknown),
    ("senpai", Unknown),
    ("sempai", Unknown),
];

/// What a name plate says about people whose name nobody mentions: "Old Man", "Girl A", "Shopkeeper".
/// Words that say nothing are here as well, because they are not names either.
pub const PEOPLE: [(&str, Gender, Option<AgeGroup>); 24] = [
    ("girl schoolgirl", Female, Some(Teen)),
    ("boy schoolboy lad", Male, Some(Teen)),
    ("woman lady madam waitress hostess actress barmaid saleswoman", Female, None),
    ("man gentleman guy fellow waiter salesman policeman", Male, None),
    ("mother mom mum mommy mummy mama", Female, Some(Middle)),
    ("father dad daddy papa", Male, Some(Middle)),
    ("aunt auntie headmistress landlady", Female, Some(Middle)),
    ("uncle headmaster landlord", Male, Some(Middle)),
    ("grandmother grandma granny crone hag", Female, Some(Old)),
    ("grandfather grandpa geezer", Male, Some(Old)),
    ("wife sister daughter bride maid", Female, Some(Young)),
    ("husband brother son groom butler", Male, Some(Young)),
    ("queen princess empress goddess witch nun priestess miko sorceress heroine duchess", Female, None),
    ("king prince emperor monk wizard sorcerer duke", Male, None),
    ("mrs ms miss", Female, None),
    ("mr mister sir lord", Male, None),
    ("baby child kid", Unknown, Some(Child)),
    ("student classmate pupil", Unknown, Some(Teen)),
    ("teacher professor principal judge director mayor boss", Unknown, Some(Middle)),
    ("doctor nurse guard soldier officer captain detective clerk shopkeeper merchant", Unknown, None),
    ("driver bartender announcer reporter receptionist secretary villager customer passenger", Unknown, None),
    ("voice stranger person somebody someone figure shadow hero god angel demon robot", Unknown, None),
    ("everyone everybody all both crowd group people students villagers guards", Unknown, None),
    ("unknown", Unknown, None),
];

/// Words that say more about the age than the person they stand with.
pub const AGES: [(&str, AgeGroup); 3] =
    [("old elderly aged ancient", Old), ("young", Young), ("little small tiny", Child)];

/// Whether a word names a kind of person and not one of them. Expects the word as `spelling` leaves it.
pub fn is_common(word: &str) -> bool {
    PEOPLE.iter().flat_map(|(words, ..)| words.split(' ')).any(|known| spelling(known) == word)
}
