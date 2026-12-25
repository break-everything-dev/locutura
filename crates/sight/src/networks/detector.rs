use std::path::Path;

use locutura_core::{PIXEL, Picture};
use locutura_onnx::{
    OnnxError, Runtime,
    ort::{inputs, session::Session, value::TensorRef},
};

use super::{Region, regions};
use crate::SightError;

/// Pictures are given to the network with sides that are multiples of this.
const GRID: usize = 32;
/// It overlooks letters at the edge of a picture, and people mark a text box or a name plate as tightly as
/// they can. So a picture gets at least this much air on all sides.
const AIR: usize = 16;
/// How the numbers were spread when it was trained: the middle of each colour, and one over its width.
/// The order is blue, green, red, as those who trained it do it.
const MIDDLE: [f32; 3] = [0.485, 0.456, 0.406];
const NARROWED: [f32; 3] = [1.0 / 0.229, 1.0 / 0.224, 1.0 / 0.225];

/// Finds text anywhere on a picture, whatever it looks like. Too slow for every picture: it looks when
/// a game is new, when a page is complete, and at the picture around the box.
#[derive(Debug)]
pub(crate) struct Detector {
    network: Session,
    input: Vec<f32>,
}

impl Detector {
    pub(crate) fn open(runtime: &Runtime, network: &Path) -> Result<Self, SightError> {
        Ok(Self { network: runtime.network(network, 1)?, input: Vec::new() })
    }

    /// Finds text on a picture that is first shrunk until its longer side has `longest` pixels.
    pub(crate) fn find(&mut self, picture: &Picture, longest: usize) -> Result<Vec<Region>, SightError> {
        let (across, down) = (picture.width() as usize, picture.height() as usize);
        if across == 0 || down == 0 {
            return Ok(Vec::new());
        }
        let shrink = (longest as f32 / across.max(down) as f32).min(1.0);
        let scaled = |length: usize| ((length as f32 * shrink).round() as usize).max(1);
        let side = |length: usize| (length + 2 * AIR).next_multiple_of(GRID);
        let inner = (scaled(across), scaled(down));
        let (width, height) = (side(inner.0), side(inner.1));
        let (left, top) = ((width - inner.0) / 2, (height - inner.1) / 2);
        self.prepare(picture, inner, (width, height), (left, top));
        let input =
            TensorRef::from_array_view(([1, 3, height, width], &*self.input)).map_err(OnnxError::from)?;
        let answer = self.network.run(inputs![input]).map_err(OnnxError::from)?;
        let (_, likely) = answer[0].try_extract_tensor::<f32>().map_err(OnnxError::from)?;
        let mut regions = regions::find(likely, width);
        for region in &mut regions {
            (region.x, region.y) = (region.x - left as f32, region.y - top as f32);
            region.stretch(across as f32 / inner.0 as f32, down as f32 / inner.1 as f32);
        }
        Ok(regions)
    }

    /// Shrinks the picture to the size `inner` and puts it into the input at `corner`. Around it, its edges
    /// go on.
    ///
    /// Every number is the average of the pixels that it stands for. Taking only some of them would lose
    /// thin letters on large screens.
    fn prepare(
        &mut self,
        picture: &Picture,
        inner: (usize, usize),
        (width, height): (usize, usize),
        (left, top): (usize, usize),
    ) {
        let area = width * height;
        self.input.clear();
        self.input.resize(3 * area, 0.0);
        let mut sums = vec![[0_u32; 3]; inner.0];
        for row in 0..inner.1 {
            sums.fill([0; 3]);
            let rows = share(row, inner.1, picture.height() as usize);
            for line in rows.clone() {
                let pixels = picture.row(line as u32).as_chunks::<PIXEL>().0;
                for (column, sum) in sums.iter_mut().enumerate() {
                    for pixel in &pixels[share(column, inner.0, pixels.len())] {
                        for part in 0..3 {
                            sum[part] += u32::from(pixel[part]);
                        }
                    }
                }
            }
            for column in 0..width {
                let from = column.saturating_sub(left).min(inner.0 - 1);
                let count = rows.len() * share(from, inner.0, picture.width() as usize).len();
                for part in 0..3 {
                    let average = sums[from][part] as f32 / (count as f32 * 255.0);
                    self.input[part * area + (top + row) * width + column] =
                        (average - MIDDLE[part]) * NARROWED[part];
                }
            }
        }
        for plane in self.input.chunks_exact_mut(area) {
            for row in (0..top).chain(top + inner.1..height) {
                let edge = row.clamp(top, top + inner.1 - 1) * width;
                plane.copy_within(edge..edge + width, row * width);
            }
        }
    }
}

/// Which of `from` pixels make the one at `at` if there are to be `to`. At least one.
fn share(at: usize, to: usize, from: usize) -> std::ops::Range<usize> {
    let begin = at * from / to;
    begin..((at + 1) * from / to).max(begin + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_is_used_once_when_a_picture_shrinks() {
        let parts: Vec<_> = (0..4).map(|at| share(at, 4, 10)).collect();
        assert_eq!(parts, [0..2, 2..5, 5..7, 7..10]);
        assert_eq!(share(3, 4, 3), 2..3, "and one is used twice if there are too few");
    }
}
