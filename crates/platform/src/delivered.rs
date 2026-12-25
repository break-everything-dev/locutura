use locutura_core::Area;

/// How many areas a camera keeps apart: the text box, the name plate, the whole picture, and one more
/// that somebody is just drawing.
const PLACES: usize = 4;

/// Which state of the window was last handed out for which area.
///
/// A window has one state, but several parts of it are looked at, some more often than others. If only
/// the last look were remembered, two areas in turn would make every picture a new one.
#[derive(Default)]
pub struct Delivered {
    /// The area, and the number of the state that it was taken from.
    known: [Option<(Area, u64)>; PLACES],
    /// Whose place is taken by the next area that is new.
    next: usize,
}

impl Delivered {
    /// Whether that state of the area has been handed out already.
    pub fn has(&self, area: Area, state: u64) -> bool {
        self.known.iter().flatten().any(|&known| known == (area, state))
    }

    /// Notes that it has been handed out now.
    pub fn note(&mut self, area: Area, state: u64) {
        if let Some(known) = self.known.iter_mut().flatten().find(|(known, _)| *known == area) {
            known.1 = state;
        } else {
            self.known[self.next] = Some((area, state));
            self.next = (self.next + 1) % PLACES;
        }
    }

    /// Forgets everything: the window has another size, so all its parts look different.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: f32) -> Area {
        Area::new(left, 0.0, 0.1, 0.1).unwrap()
    }

    #[test]
    fn two_areas_in_turn_are_kept_apart() {
        let mut delivered = Delivered::default();
        delivered.note(area(0.1), 1);
        delivered.note(area(0.2), 1);
        assert!(delivered.has(area(0.1), 1) && delivered.has(area(0.2), 1));
        assert!(!delivered.has(area(0.1), 2), "the window has changed since");
        delivered.note(area(0.1), 2);
        assert!(delivered.has(area(0.1), 2) && !delivered.has(area(0.2), 2));
    }

    #[test]
    fn an_area_that_was_forgotten_is_new_again() {
        let mut delivered = Delivered::default();
        for number in 0..=PLACES {
            delivered.note(area(number as f32 / 10.0), 7);
        }
        assert!(!delivered.has(area(0.0), 7));
        assert!(delivered.has(area(0.1), 7) && delivered.has(area(0.4), 7));
    }
}
