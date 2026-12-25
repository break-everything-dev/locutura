//! From a map that says for every place how likely there is text, to rectangles around it.

use locutura_core::{PIXEL, Picture, PixelArea};

/// What is more likely than this belongs to a text.
const LIKELY: f32 = 0.2;
/// A text is one if its places are as likely as this on average.
const SURE: f32 = 0.4;
/// Smaller spots than this, in places, are dust.
const SMALLEST: f32 = 3.0;
/// The map shows only the middle of the letters. The rectangle grows by this part of its area over its
/// circumference, on every side.
const GROWTH: f32 = 1.4;
/// Text that leans more than this, in degrees, is not looked for.
const STEEPEST: i16 = 30;

/// A rectangle around a line of text. It may lean, as drawn sounds often do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Region {
    /// The middle, in pixels.
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// Along the line and across it.
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// How far the line leans, in radians. Positive runs down to the right.
    pub(crate) lean: f32,
}

/// Finds the rectangles in a map of rows that are `width` places long.
pub(super) fn find(likely: &[f32], width: usize) -> Vec<Region> {
    let mut seen = vec![false; likely.len()];
    let (mut waiting, mut spot) = (Vec::new(), Spot::default());
    let mut regions = Vec::new();
    for start in 0..likely.len() {
        if seen[start] || likely[start] <= LIKELY {
            continue;
        }
        seen[start] = true;
        waiting.push(start);
        spot.clear();
        while let Some(at) = waiting.pop() {
            let (column, row) = (at % width, at / width);
            spot.add(column, row, likely[at]);
            for row in row.saturating_sub(1)..=row + 1 {
                for column in column.saturating_sub(1)..=(column + 1).min(width - 1) {
                    let next = row * width + column;
                    if next < likely.len() && !seen[next] && likely[next] > LIKELY {
                        seen[next] = true;
                        waiting.push(next);
                    }
                }
            }
        }
        regions.extend(spot.region());
    }
    regions
}

/// Places that hang together.
#[derive(Default)]
struct Spot {
    /// The first and last column of each of its rows, by the number of the row.
    rows: std::collections::BTreeMap<usize, (usize, usize)>,
    count: usize,
    likely: f32,
}

impl Spot {
    fn clear(&mut self) {
        self.rows.clear();
        (self.count, self.likely) = (0, 0.0);
    }

    fn add(&mut self, column: usize, row: usize, likely: f32) {
        self.count += 1;
        self.likely += likely;
        let ends = self.rows.entry(row).or_insert((column, column));
        *ends = (ends.0.min(column), ends.1.max(column));
    }

    fn region(&self) -> Option<Region> {
        if self.likely < SURE * self.count as f32 {
            return None;
        }
        let level = self.around(0.0);
        if level.width < SMALLEST || level.height < SMALLEST {
            return None;
        }
        let area = |region: &Region| region.width * region.height;
        let leaning = (-STEEPEST..=STEEPEST)
            .step_by(2)
            .map(|degrees| self.around(f32::from(degrees).to_radians()))
            .min_by(|one, other| area(one).total_cmp(&area(other)))?;
        // Nearly all text is level, and round spots would lean at random.
        let mut region = if area(&leaning) < 0.85 * area(&level) { leaning } else { level };
        let growth = area(&region) * GROWTH / (region.width + region.height);
        region.width += growth;
        region.height += growth;
        Some(region)
    }

    /// The rectangle around it that leans so much.
    fn around(&self, lean: f32) -> Region {
        let (sin, cos) = lean.sin_cos();
        let (mut left, mut right, mut top, mut bottom) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for (&row, &(first, last)) in &self.rows {
            // The four corners of the row, because places have a size.
            for (x, y) in [(first, row), (last + 1, row), (first, row + 1), (last + 1, row + 1)] {
                let (x, y) = (x as f32, y as f32);
                let (along, across) = (x.mul_add(cos, y * sin), y.mul_add(cos, -x * sin));
                (left, right) = (left.min(along), right.max(along));
                (top, bottom) = (top.min(across), bottom.max(across));
            }
        }
        let (along, across) = (f32::midpoint(left, right), f32::midpoint(top, bottom));
        Region {
            x: along.mul_add(cos, -across * sin),
            y: across.mul_add(cos, along * sin),
            width: right - left,
            height: bottom - top,
            lean,
        }
    }
}

impl Region {
    /// Turns places of the map into pixels of the picture.
    pub(super) fn stretch(&mut self, across: f32, down: f32) {
        self.x *= across;
        self.y *= down;
        self.width *= across;
        self.height *= down;
    }

    pub(crate) const fn is_level(&self) -> bool {
        self.lean == 0.0
    }

    pub(crate) const fn left(&self) -> f32 {
        self.x - self.width / 2.0
    }

    pub(crate) const fn right(&self) -> f32 {
        self.x + self.width / 2.0
    }

    pub(crate) const fn top(&self) -> f32 {
        self.y - self.height / 2.0
    }

    pub(crate) const fn bottom(&self) -> f32 {
        self.y + self.height / 2.0
    }

    /// The upright part of a picture around it. Nothing if it lies outside.
    pub(crate) fn area(&self, picture: &Picture) -> Option<PixelArea> {
        let (sin, cos) = self.lean.abs().sin_cos();
        let across = self.width.mul_add(cos, self.height * sin) / 2.0;
        let down = self.width.mul_add(sin, self.height * cos) / 2.0;
        let along = |middle: f32, half: f32, length: u32| {
            let first = (middle - half).max(0.0) as u32;
            let last = ((middle + half).ceil().max(0.0) as u32).min(length);
            (last > first).then(|| (first, last - first))
        };
        let (left, width) = along(self.x, across, picture.width())?;
        let (top, height) = along(self.y, down, picture.height())?;
        Some(PixelArea { left, top, width, height })
    }

    /// What is in it, turned so that the text is level.
    pub(crate) fn levelled(&self, picture: &Picture) -> Picture {
        let (width, height) = (self.width.max(1.0) as u32, self.height.max(1.0) as u32);
        let mut level = Picture::new(width, height);
        if picture.is_empty() {
            return level;
        }
        let (sin, cos) = self.lean.sin_cos();
        let (right, bottom) = ((picture.width() - 1) as f32, (picture.height() - 1) as f32);
        let pixels = level.reset(width, height).as_chunks_mut::<PIXEL>().0;
        for (at, pixel) in pixels.iter_mut().enumerate() {
            let along = (at as u32 % width) as f32 + 0.5 - self.width / 2.0;
            let across = (at as u32 / width) as f32 + 0.5 - self.height / 2.0;
            let x = (along.mul_add(cos, -across * sin) + self.x).clamp(0.0, right) as usize;
            let y = (along.mul_add(sin, across * cos) + self.y).clamp(0.0, bottom) as u32;
            *pixel = picture.row(y).as_chunks::<PIXEL>().0[x];
        }
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 100;

    fn map(is_text: impl Fn(f32, f32) -> bool) -> Vec<f32> {
        (0..WIDTH * 60)
            .map(|at| if is_text((at % WIDTH) as f32 + 0.5, (at / WIDTH) as f32 + 0.5) { 0.9 } else { 0.05 })
            .collect()
    }

    #[test]
    fn two_lines_are_two_regions() {
        let two =
            map(|x, y| (10.0..70.0).contains(&x) && ((10.0..18.0).contains(&y) || (30.0..38.0).contains(&y)));
        let regions = find(&two, WIDTH);
        assert_eq!(regions.len(), 2);
        let first = regions[0];
        assert!(first.is_level());
        assert_eq!((first.x, first.y), (40.0, 14.0));
        let growth = 60.0 * 8.0 * GROWTH / 68.0;
        assert!((first.height - 8.0 - growth).abs() < 0.01, "{first:?}");
        assert!((first.width - 60.0 - growth).abs() < 0.01, "{first:?}");
    }

    #[test]
    fn dust_and_doubtful_spots_are_left_out() {
        let dust = map(|x, y| (10.0..12.0).contains(&x) && (10.0..30.0).contains(&y));
        assert_eq!(find(&dust, WIDTH), []);
        let mut faint = map(|x, y| (10.0..70.0).contains(&x) && (10.0..18.0).contains(&y));
        for likely in &mut faint {
            *likely *= 0.35;
        }
        assert_eq!(find(&faint, WIDTH), []);
    }

    #[test]
    fn a_line_that_leans_is_found_as_it_stands() {
        let lean = 12.0_f32.to_radians();
        let leaning = map(|x, y| {
            let (x, y) = (x - 50.0, y - 30.0);
            let (along, across) = (x * lean.cos() + y * lean.sin(), y * lean.cos() - x * lean.sin());
            along.abs() < 35.0 && across.abs() < 5.0
        });
        let regions = find(&leaning, WIDTH);
        assert_eq!(regions.len(), 1);
        assert!((regions[0].lean - lean).abs() < 0.05, "{regions:?}");
        assert!((regions[0].x - 50.0).abs() < 1.0 && (regions[0].y - 30.0).abs() < 1.0);
    }

    #[test]
    fn what_leans_is_made_level() {
        let mut picture = Picture::new(100, 60);
        let lean = 0.2_f32;
        let row = |x: f32| 30.0 + (x - 50.0) * lean.tan();
        for (at, pixel) in picture.reset(100, 60).as_chunks_mut::<PIXEL>().0.iter_mut().enumerate() {
            let (x, y) = ((at % 100) as f32, (at / 100) as f32);
            *pixel = [if (y - row(x)).abs() < 2.0 { 255 } else { 0 }; PIXEL];
        }
        let region = Region { x: 50.0, y: 30.0, width: 60.0, height: 20.0, lean };
        let level = region.levelled(&picture);
        let bright =
            |row: u32| level.row(row).as_chunks::<PIXEL>().0.iter().filter(|pixel| pixel[0] > 0).count();
        assert!(bright(10) >= 58, "the line fills the middle row from end to end");
        assert_eq!(bright(3) + bright(17), 0);
    }
}
