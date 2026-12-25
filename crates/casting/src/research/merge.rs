use locutura_core::{Basis, Character, CharacterId, Fact, Profile};

use super::Findings;
use crate::names::{Likeness, likeness};
use crate::store::{MOST_CHARACTERS, MOST_MANNERS, from_title, numbered};

/// Puts findings into a profile, new or old, and says in sentences what did not fit.
///
/// Better knowledge replaces worse: the player's word, then what a source says, then what somebody
/// concluded. Between equals the older stays, so that asking again never makes a game sound different.
/// Voices that have been given stay in any case, and nobody is removed.
pub fn merge(profile: &mut Profile, found: Findings) -> Vec<String> {
    let mut remarks = found.remarks;
    if profile.title.is_empty() {
        profile.title = found.title;
    }
    improve_or_take(&mut profile.setting, found.setting);
    improve_or_take(&mut profile.voiced, found.voiced);
    for source in found.sources {
        if !profile.sources.contains(&source) {
            profile.sources.push(source);
        }
    }

    let known = profile.cast.len();
    let mut left_out = 0;
    let partners = perhaps(&profile.cast, &found.cast);
    for (newcomer, partner) in found.cast.into_iter().zip(partners) {
        let certain = |known: &Character| likeness(known, &newcomer) == Likeness::Certain;
        // Those who have just come in are compared as well: a source may list the same name twice.
        let place = profile.cast.iter().position(certain).or(partner);
        match place {
            Some(place) => complete(&mut profile.cast[place], newcomer),
            None if profile.cast.len() >= MOST_CHARACTERS => left_out += 1,
            None => {
                let id = free_id(&profile.cast, &newcomer.name);
                profile.cast.push(Character { id, ..newcomer });
            }
        }
    }
    // The newcomers in the order of their importance, behind those who were there before.
    profile.cast[known..].sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.name.cmp(&b.name)));
    if left_out > 0 {
        remarks.push(format!("{left_out} more characters did not fit into the profile."));
    }
    remarks
}

/// An id that nobody in the cast has.
fn free_id(cast: &[Character], name: &str) -> CharacterId {
    let name = from_title(name, "somebody");
    let mut number = 1;
    loop {
        let id = CharacterId(numbered(&name, number));
        if cast.iter().all(|character| character.id != id) {
            return id;
        }
        number += 1;
    }
}

/// For each of `found` the place in `cast` of somebody whose name is a part of theirs, or the other way
/// round, if nobody else on either side could be meant.
fn perhaps(cast: &[Character], found: &[Character]) -> Vec<Option<usize>> {
    let alike = |known: &Character, new: &Character| likeness(known, new) != Likeness::None;
    let only =
        |mut places: Box<dyn Iterator<Item = usize> + '_>| places.next().filter(|_| places.next().is_none());
    found
        .iter()
        .map(|new| {
            let place = only(Box::new((0..cast.len()).filter(|&place| alike(&cast[place], new))))?;
            only(Box::new((0..found.len()).filter(|&other| alike(&cast[place], &found[other]))))
                .map(|_| place)
        })
        .collect()
}

fn complete(known: &mut Character, new: Character) {
    improve(&mut known.gender, new.gender);
    improve(&mut known.age, new.age);
    known.weight = known.weight.max(new.weight);
    for name in std::iter::once(new.name).chain(new.aliases) {
        if name != known.name && !known.aliases.contains(&name) {
            known.aliases.push(name);
        }
    }
    // Once the player has changed the list, what is missing in it is missing on purpose.
    if known.manner.iter().all(|manner| manner.basis != Basis::Player) {
        for manner in new.manner {
            let is_new = known.manner.iter().all(|old| old.value != manner.value);
            if is_new && known.manner.len() < MOST_MANNERS {
                known.manner.push(manner);
            }
        }
    }
}

fn improve_or_take<T>(known: &mut Option<Fact<T>>, new: Option<Fact<T>>) {
    match (known, new) {
        (Some(known), Some(new)) => improve(known, new),
        (known @ None, new) => *known = new,
        (Some(_), None) => {}
    }
}

fn improve<T>(known: &mut Fact<T>, new: Fact<T>) {
    if strength(new.basis) > strength(known.basis) {
        *known = new;
    }
}

const fn strength(basis: Basis) -> u8 {
    match basis {
        Basis::Player => 3,
        Basis::Documented => 2,
        Basis::Inferred => 1,
        Basis::Default => 0,
    }
}
