/// What can stand in the way, the most important first: without a window there is nothing to read, and
/// without a loudspeaker nobody hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Window,
    Sound,
    Speech,
    Scene,
    Profile,
    Settings,
    Shortcuts,
    Errands,
}

/// Everything that stands in the way at the moment.
#[derive(Debug, Default)]
pub struct Troubles {
    known: Vec<(Place, String)>,
}

impl Troubles {
    /// Something is wrong at that place, or nothing is any more.
    pub fn set(&mut self, place: Place, trouble: Option<String>) {
        self.known.retain(|(known, _)| *known != place);
        self.known.extend(trouble.filter(|trouble| !trouble.is_empty()).map(|trouble| (place, trouble)));
        self.known.sort_by_key(|(place, _)| *place);
    }

    /// The most important one, or an empty text.
    pub fn worst(&self) -> &str {
        self.known.first().map_or("", |(_, trouble)| trouble)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_is_told_until_it_is_over() {
        let mut troubles = Troubles::default();
        assert_eq!(troubles.worst(), "");
        troubles.set(Place::Shortcuts, Some("F1 is taken.".into()));
        troubles.set(Place::Sound, Some("No loudspeaker.".into()));
        assert_eq!(troubles.worst(), "No loudspeaker.");
        troubles.set(Place::Sound, None);
        assert_eq!(troubles.worst(), "F1 is taken.");
    }
}
