use locutura_core::Picture;

/// Finds out as cheaply as possible whether a picture is another one than the last.
///
/// Letters are at least as high as a full stop, so not every row has to be compared.
#[derive(Debug, Default)]
pub(super) struct Watch {
    size: (u32, u32),
    rows: Vec<u8>,
}

impl Watch {
    /// Remembers the picture and says whether it differs from the one before in a row that was
    /// compared. `em` is the size of the letters, if it is known.
    pub(super) fn differs(&mut self, picture: &Picture, em: Option<f32>) -> bool {
        /// A full stop is about so high, in em.
        const FULL_STOP: f32 = 0.09;

        let step = em.map_or(1, |em| ((FULL_STOP * em) as usize).max(1));
        let size = (picture.width(), picture.height());
        let rows = || (0..picture.height()).step_by(step).map(|row| picture.row(row));
        let length = rows().len() * picture.width() as usize * locutura_core::PIXEL;
        if self.size == size && self.rows.len() == length {
            let width = (length / rows().len().max(1)).max(1);
            if rows().zip(self.rows.chunks_exact(width)).all(|(now, before)| now == before) {
                return false;
            }
        }
        self.size = size;
        self.rows.clear();
        for row in rows() {
            self.rows.extend_from_slice(row);
        }
        true
    }

    /// Forgets the picture, so that the next one is looked at in any case.
    pub(super) fn forget(&mut self) {
        self.rows.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_picture_that_differs_is_worth_a_look() {
        let mut watch = Watch::default();
        let mut picture = Picture::new(40, 30);
        assert!(watch.differs(&picture, None));
        assert!(!watch.differs(&picture, None));
        for em in [None, Some(20.0), Some(60.0)] {
            watch.differs(&picture, em);
            // A full stop.
            let size = em.map_or(1, |em| (em * 0.12) as usize).max(1);
            for row in 20..20 + size {
                picture.reset(40, 30)[row * 160 + 40] ^= 255;
            }
            assert!(watch.differs(&picture, em), "{em:?}");
            assert!(!watch.differs(&picture, em));
        }
        assert!(watch.differs(&Picture::new(30, 40), None));
    }
}
