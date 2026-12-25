use std::path::Path;

use locutura_core::{PIXEL, Picture, PixelArea};
use locutura_onnx::{
    OnnxError, Runtime,
    ort::{inputs, session::Session, value::TensorRef},
};

use super::Letters;
use crate::SightError;

/// The rows of a line as the network wants them.
const HEIGHT: usize = 48;
/// The network answers once for so many columns.
const STEP: usize = 8;

/// Reads one line of text.
#[derive(Debug)]
pub(crate) struct Recogniser {
    network: Session,
    alphabet: Letters,
    /// The line as numbers. Kept, so that reading costs no large allocation.
    input: Vec<f32>,
    /// For every column of the input the two columns of the picture between which it lies.
    columns: Vec<Between>,
}

/// What was read, from left to right, blanks included.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Reading {
    pub(crate) letters: Vec<Letter>,
}

/// One letter as it was read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Letter {
    pub(crate) glyph: char,
    /// Where it stands, in pixels of the picture it was read from.
    pub(crate) column: f32,
    /// How sure the network is, from 0 to 1.
    pub(crate) confidence: f32,
}

#[derive(Debug, Clone, Copy)]
struct Between {
    first: usize,
    second: usize,
    /// How much of the second.
    share: f32,
}

impl Recogniser {
    pub(crate) fn open(runtime: &Runtime, network: &Path, letters: &Path) -> Result<Self, SightError> {
        let alphabet = Letters::open(letters)?;
        let network = runtime.network(network, 1)?;
        Ok(Self { network, alphabet, input: Vec::new(), columns: Vec::new() })
    }

    /// Reads what stands in a part of a picture.
    pub(crate) fn read(&mut self, picture: &Picture, area: PixelArea) -> Result<Reading, SightError> {
        let columns = self.prepare(picture, area);
        let input =
            TensorRef::from_array_view(([1, 3, HEIGHT, columns], &*self.input)).map_err(OnnxError::from)?;
        let answer = self.network.run(inputs![input]).map_err(OnnxError::from)?;
        let (_, sure) = answer[0].try_extract_tensor::<f32>().map_err(OnnxError::from)?;
        let mut reading = Reading::default();
        let mut before = 0;
        for (step, sure) in sure.chunks_exact(self.alphabet.classes()).enumerate() {
            let (class, confidence) = most(sure);
            // The same answer twice in a row is the same letter, unless there is "nothing" between them.
            if class != before
                && let Some(glyph) = self.alphabet.letter(class)
            {
                let column = ((step * STEP + STEP / 2) * area.height as usize) as f32 / HEIGHT as f32;
                reading.letters.push(Letter { glyph, column: area.left as f32 + column, confidence });
            }
            before = class;
        }
        Ok(reading)
    }

    /// Stretches or shrinks a part of a picture to the height that the network wants, as numbers from
    /// -1 to 1: first all the blue, then the green, then the red. Returns how many columns it has.
    fn prepare(&mut self, picture: &Picture, area: PixelArea) -> usize {
        let (width, height) = (area.width as usize, area.height as usize);
        let wanted = (HEIGHT * width).div_ceil(height).max(1);
        // What is left over stays grey. Filling up to a fixed width, as others do, changes nothing but the time.
        let filled = wanted.next_multiple_of(STEP);
        self.input.clear();
        self.input.resize(3 * HEIGHT * filled, 0.0);
        self.columns.clear();
        self.columns.extend((0..wanted).map(|column| Between::of(column, wanted, width)));
        let (blue, rest) = self.input.split_at_mut(HEIGHT * filled);
        let (green, red) = rest.split_at_mut(HEIGHT * filled);
        let left = area.left as usize * PIXEL;
        let line =
            |row: usize| picture.row(area.top + row as u32)[left..][..width * PIXEL].as_chunks::<PIXEL>().0;
        for row in 0..HEIGHT {
            let rows = Between::of(row, HEIGHT, height);
            let (upper, lower) = (line(rows.first), line(rows.second));
            for (column, between) in self.columns.iter().enumerate() {
                let mix = |part: usize| {
                    let along = |line: &[[u8; PIXEL]]| {
                        let (first, second) = (line[between.first][part], line[between.second][part]);
                        f32::from(first).mul_add(1.0 - between.share, f32::from(second) * between.share)
                    };
                    along(upper).mul_add(1.0 - rows.share, along(lower) * rows.share) / 127.5 - 1.0
                };
                let at = row * filled + column;
                (blue[at], green[at], red[at]) = (mix(0), mix(1), mix(2));
            }
        }
        filled
    }
}

impl Between {
    /// Where the middle of a pixel lies if `from` pixels become `to`.
    fn of(at: usize, to: usize, from: usize) -> Self {
        let place = (at as f32 + 0.5) * from as f32 / to as f32 - 0.5;
        let place = place.clamp(0.0, (from - 1) as f32);
        let first = place as usize;
        Self { first, second: (first + 1).min(from - 1), share: place.fract() }
    }
}

/// The largest number and its place.
fn most(numbers: &[f32]) -> (usize, f32) {
    let first = (0, f32::MIN);
    numbers
        .iter()
        .enumerate()
        .fold(first, |most, (at, &number)| if number > most.1 { (at, number) } else { most })
}

impl Reading {
    /// All letters as one text.
    pub(crate) fn text(&self) -> String {
        self.letters.iter().map(|letter| letter.glyph).collect()
    }

    /// How sure the network was on average, from 0 to 1.
    pub(crate) fn confidence(&self) -> f32 {
        let sum: f32 = self.letters.iter().map(|letter| letter.confidence).sum();
        sum / self.letters.len().max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_lies_between_those_it_is_made_of() {
        let halved = Between::of(1, 2, 4);
        assert_eq!((halved.first, halved.second), (2, 3));
        assert!((halved.share - 0.5).abs() < 0.001);
        let (first, last) = (Between::of(0, 8, 4), Between::of(7, 8, 4));
        assert_eq!((first.first, first.share), (0, 0.0), "nothing lies before the first pixel");
        assert_eq!((last.first, last.second), (3, 3));
    }

    #[test]
    fn the_largest_answer_wins() {
        assert_eq!(most(&[0.1, 0.7, 0.2]), (1, 0.7));
    }
}
