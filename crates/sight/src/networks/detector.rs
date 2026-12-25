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
        let side = |length: usize| ((length as f32 * shrink / GRID as f32).round() as usize).max(1) * GRID;
        let (width, height) = (side(across), side(down));
        self.prepare(picture, width, height);
        let input =
            TensorRef::from_array_view(([1, 3, height, width], &*self.input)).map_err(OnnxError::from)?;
        let answer = self.network.run(inputs![input]).map_err(OnnxError::from)?;
        let (_, likely) = answer[0].try_extract_tensor::<f32>().map_err(OnnxError::from)?;
        let mut regions = regions::find(likely, width);
        for region in &mut regions {
            region.stretch(across as f32 / width as f32, down as f32 / height as f32);
        }
        Ok(regions)
    }

    /// Every number is the average of the pixels that it stands for. Taking only some of them would lose
    /// thin letters on large screens.
    fn prepare(&mut self, picture: &Picture, width: usize, height: usize) {
        let area = width * height;
        self.input.clear();
        self.input.resize(3 * area, 0.0);
        let mut sums = vec![[0_u32; 3]; width];
        for row in 0..height {
            sums.fill([0; 3]);
            let rows = share(row, height, picture.height() as usize);
            for line in rows.clone() {
                let pixels = picture.row(line as u32).as_chunks::<PIXEL>().0;
                for (column, sum) in sums.iter_mut().enumerate() {
                    for pixel in &pixels[share(column, width, pixels.len())] {
                        for part in 0..3 {
                            sum[part] += u32::from(pixel[part]);
                        }
                    }
                }
            }
            for (column, sum) in sums.iter().enumerate() {
                let count = rows.len() * share(column, width, picture.width() as usize).len();
                for part in 0..3 {
                    let average = sum[part] as f32 / (count as f32 * 255.0);
                    self.input[part * area + row * width + column] =
                        (average - MIDDLE[part]) * NARROWED[part];
                }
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
