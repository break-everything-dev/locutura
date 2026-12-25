//! How to get from one list to another without touching what stays. Whoever is reading a row, or has the
//! keyboard in it, keeps it.

/// One change of a list. Every step counts places in the list as the steps before it have left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// This many rows go, from this place on.
    Remove {
        /// The first of them.
        at: usize,
        /// How many.
        count: usize,
    },
    /// A row moves up.
    Move {
        /// Where it is.
        from: usize,
        /// Where it goes.
        to: usize,
    },
    /// A new row, whose content is at the same place in the new list.
    Insert {
        /// The place.
        at: usize,
    },
}

/// The steps from `old` to `new`, both being the keys of the rows.
pub fn steps<Key: PartialEq>(old: &[Key], new: &[Key]) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut list: Vec<&Key> = Vec::with_capacity(old.len());
    for key in old {
        if new.contains(key) {
            list.push(key);
        } else if let Some(Step::Remove { at, count }) = steps.last_mut()
            && *at == list.len()
        {
            *count += 1;
        } else {
            steps.push(Step::Remove { at: list.len(), count: 1 });
        }
    }
    for (at, key) in new.iter().enumerate() {
        if list.get(at) == Some(&key) {
            continue;
        }
        if let Some(from) = list.iter().skip(at).position(|one| *one == key).map(|further| at + further) {
            list.remove(from);
            steps.push(Step::Move { from, to: at });
        } else {
            steps.push(Step::Insert { at });
        }
        list.insert(at, key);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(old: &str, new: &str) -> (Vec<char>, usize) {
        let (mut list, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let steps = steps(&list, &new);
        for step in &steps {
            match *step {
                Step::Remove { at, count } => drop(list.drain(at..at + count)),
                Step::Move { from, to } => {
                    let row = list.remove(from);
                    list.insert(to, row);
                }
                Step::Insert { at } => list.insert(at, new[at]),
            }
        }
        (list, steps.len())
    }

    #[test]
    fn the_steps_lead_to_the_new_list() {
        let lists = ["", "abc", "cba", "xaybzc", "ac", "bcda", "q"];
        for old in lists {
            for new in lists {
                assert_eq!(apply(old, new).0, new.chars().collect::<Vec<_>>(), "{old} to {new}");
            }
        }
    }

    #[test]
    fn what_stays_is_not_touched() {
        assert_eq!(apply("abc", "abc").1, 0);
        assert_eq!(apply("abcdef", "aef").1, 1);
        assert_eq!(apply("abc", "abcd").1, 1);
    }
}
