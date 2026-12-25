use crate::PixelArea;

/// Pixels as the screen has them: four bytes each, blue, green, red and one that is not used,
/// line after line without gaps. The buffer is meant to be used again and again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// Bytes in a pixel.
pub const PIXEL: usize = 4;

impl Picture {
    /// A black picture.
    pub fn new(width: u32, height: u32) -> Self {
        let mut picture = Self::default();
        picture.reset(width, height);
        picture
    }

    /// Pixels in a row.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Rows.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Whether it has no pixels.
    pub const fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// All bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Gives it another size, keeps the memory, and returns the bytes to be filled. What they contain
    /// until then is left open.
    pub fn reset(&mut self, width: u32, height: u32) -> &mut [u8] {
        (self.width, self.height) = (width, height);
        self.pixels.resize(width as usize * height as usize * PIXEL, 0);
        &mut self.pixels
    }

    /// One row of pixels.
    ///
    /// # Panics
    /// If there is no such row.
    pub fn row(&self, row: u32) -> &[u8] {
        let length = self.width as usize * PIXEL;
        &self.pixels[row as usize * length..][..length]
    }

    /// A copy of a part. What reaches beyond the picture is left out.
    pub fn part(&self, area: PixelArea) -> Self {
        let left = area.left.min(self.width);
        let top = area.top.min(self.height);
        let (width, height) = (area.width.min(self.width - left), area.height.min(self.height - top));
        let mut pixels = Vec::with_capacity(width as usize * height as usize * PIXEL);
        for row in top..top + height {
            pixels.extend_from_slice(&self.row(row)[left as usize * PIXEL..][..width as usize * PIXEL]);
        }
        Self { width, height, pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_cut_at_the_edges() {
        let mut picture = Picture::new(3, 2);
        for (number, byte) in picture.reset(3, 2).iter_mut().enumerate() {
            *byte = (number / PIXEL) as u8;
        }
        let part = picture.part(PixelArea { left: 1, top: 1, width: 9, height: 9 });
        assert_eq!((part.width(), part.height()), (2, 1));
        assert_eq!(part.bytes(), [4, 4, 4, 4, 5, 5, 5, 5]);
    }
}
