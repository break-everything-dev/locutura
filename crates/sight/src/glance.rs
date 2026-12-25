use locutura_core::{PIXEL, Picture};

/// What a picture looks like from far away. Two of them tell whether the scene has changed, without
/// being disturbed by a character that blinks or by snow that falls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glance {
    /// The average colour of each part of the picture.
    parts: Vec<[u8; 3]>,
}

/// Parts in a row, and rows.
const ACROSS: u32 = 16;
const DOWN: u32 = 9;

impl Glance {
    /// Looks at a picture. That takes a few microseconds, because only some of the pixels are used.
    pub fn at(picture: &Picture) -> Self {
        /// In each direction, so many pixels of a part are enough.
        const LOOKED_AT: u32 = 8;

        let (width, height) = (picture.width(), picture.height());
        if picture.is_empty() {
            return Self { parts: Vec::new() };
        }
        let part = |across: u32, down: u32| {
            let mut sum = [0_u32; 3];
            for y in 0..LOOKED_AT {
                let row = picture.row((down * LOOKED_AT + y) * height / (DOWN * LOOKED_AT));
                for x in 0..LOOKED_AT {
                    let column = (across * LOOKED_AT + x) * width / (ACROSS * LOOKED_AT);
                    let pixel = &row[column as usize * PIXEL..];
                    for (sum, part) in sum.iter_mut().zip(pixel) {
                        *sum += u32::from(*part);
                    }
                }
            }
            sum.map(|sum| (sum / (LOOKED_AT * LOOKED_AT)) as u8)
        };
        let parts = (0..DOWN).flat_map(|down| (0..ACROSS).map(move |across| (across, down)));
        Self { parts: parts.map(|(across, down)| part(across, down)).collect() }
    }

    /// Whether the other picture shows another scene: more than a third of it has another colour.
    pub fn is_another_scene(&self, other: &Self) -> bool {
        /// Smaller differences are light that flickers.
        const VISIBLE: u8 = 24;

        if self.parts.len() != other.parts.len() {
            return true;
        }
        let differs = |(one, other): &(&[u8; 3], &[u8; 3])| {
            one.iter().zip(*other).any(|(one, other)| one.abs_diff(*other) > VISIBLE)
        };
        self.parts.iter().zip(&other.parts).filter(differs).count() * 3 > self.parts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose left part has one colour and the rest another one.
    fn picture(left: u32, one: u8, other: u8) -> Picture {
        let mut picture = Picture::new(320, 180);
        for (at, pixel) in picture.reset(320, 180).as_chunks_mut::<PIXEL>().0.iter_mut().enumerate() {
            *pixel = [if (at as u32 % 320) < left { one } else { other }; PIXEL];
        }
        picture
    }

    #[test]
    fn somebody_who_comes_in_does_not_make_a_new_scene_but_another_place_does() {
        let room = Glance::at(&picture(0, 0, 90));
        assert!(!room.is_another_scene(&Glance::at(&picture(0, 0, 100))), "the light flickers");
        assert!(!room.is_another_scene(&Glance::at(&picture(80, 200, 90))), "somebody comes in");
        assert!(room.is_another_scene(&Glance::at(&picture(0, 0, 200))), "the sun rises");
        assert!(room.is_another_scene(&Glance::at(&picture(200, 200, 90))));
    }

    #[test]
    fn no_picture_is_another_scene_than_any() {
        let nothing = Glance::at(&Picture::default());
        assert!(nothing.is_another_scene(&Glance::at(&picture(0, 0, 90))));
        assert!(!nothing.is_another_scene(&nothing));
    }
}
