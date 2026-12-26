//! For tests: a sheet on which something like letters is drawn, and networks that know what was drawn.
//!
//! What the rules need of a letter is its size, its strokes and the gaps between them. So these letters
//! are made of a few bars. The stand-in for the networks looks up what stands where.

use std::{cell::RefCell, rc::Rc};

use locutura_core::{PIXEL, Picture, PixelArea};

use crate::SightError;
use crate::networks::{Letter, Networks, Reading, Region};

/// How something is written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pen {
    /// Blue, green, red.
    pub(crate) colour: [u8; 3],
    pub(crate) outline: Option<[u8; 3]>,
    /// From the top of an l to the bottom of a g.
    pub(crate) size: u32,
    /// Between letters, and between words, in hundredths of the size.
    pub(crate) spacing: u32,
    pub(crate) blank: u32,
}

impl Default for Pen {
    fn default() -> Self {
        Self { colour: [255; 3], outline: None, size: 30, spacing: 5, blank: 32 }
    }
}

/// A picture, and what has been written on it.
#[derive(Debug, Clone)]
pub(crate) struct Sheet {
    pub(crate) picture: Picture,
    written: Vec<Written>,
}

/// A letter in its place.
#[derive(Debug, Clone, Copy)]
struct Written {
    glyph: char,
    area: PixelArea,
    /// Whether a blank comes before it.
    after_blank: bool,
}

impl Sheet {
    pub(crate) fn new(width: u32, height: u32, colour: [u8; 3]) -> Self {
        let mut sheet = Self { picture: Picture::new(width, height), written: Vec::new() };
        sheet.fill(PixelArea { left: 0, top: 0, width, height }, colour);
        sheet
    }

    /// A dark box, as most games have it.
    pub(crate) fn dark() -> Self {
        Self::new(900, 200, [70, 30, 30])
    }

    pub(crate) fn fill(&mut self, area: PixelArea, colour: [u8; 3]) {
        let (width, height) = (self.picture.width(), self.picture.height());
        let right = (area.left + area.width).min(width) as usize;
        let pixels = self.picture.reset(width, height).as_chunks_mut::<PIXEL>().0;
        for row in area.top..(area.top + area.height).min(height) {
            let row = &mut pixels[row as usize * width as usize..][..width as usize];
            row[(area.left as usize).min(right)..right].fill([colour[0], colour[1], colour[2], 0]);
        }
    }

    /// Writes a line that begins there, and returns where it ends.
    pub(crate) fn write(&mut self, left: u32, top: u32, text: &str, pen: Pen) -> u32 {
        let part = |hundredths: u32| (hundredths * pen.size).div_ceil(100);
        let mut at = left;
        let mut after_blank = !self.written.is_empty();
        for glyph in text.chars() {
            if glyph == ' ' {
                (at, after_blank) = (at + part(pen.blank - pen.spacing), true);
                continue;
            }
            let bars = bars(glyph);
            let right = bars.iter().map(|bar| bar[0] + bar[2]).max().unwrap_or(0);
            let place = |bar: &[u32; 4]| PixelArea {
                left: at + part(bar[0]),
                top: top + part(bar[1]),
                width: part(bar[2]),
                height: part(bar[3]),
            };
            if let Some(outline) = pen.outline {
                for area in bars.iter().map(place) {
                    let (left, top) = (area.left.saturating_sub(2), area.top.saturating_sub(2));
                    self.fill(
                        PixelArea { left, top, width: area.width + 4, height: area.height + 4 },
                        outline,
                    );
                }
            }
            for area in bars.iter().map(place) {
                self.fill(area, pen.colour);
            }
            let area = PixelArea { left: at, top, width: part(right), height: pen.size };
            self.written.push(Written { glyph, area, after_blank });
            after_blank = false;
            at += part(right + pen.spacing);
        }
        at - part(pen.spacing).min(at)
    }

    /// How long a line would be.
    pub(crate) fn length(text: &str, pen: Pen) -> u32 {
        Self::new(1, 1, [0; 3]).write(0, 0, text, pen)
    }
}

/// The bars of a letter: left, top, width and height in hundredths of its size.
fn bars(glyph: char) -> &'static [[u32; 4]] {
    match glyph {
        '.' => &[[2, 66, 11, 11]],
        ',' => &[[2, 66, 11, 22]],
        '\'' => &[[2, 0, 9, 24]],
        '"' => &[[2, 0, 9, 24], [16, 0, 9, 24]],
        '!' => &[[2, 0, 11, 55], [2, 66, 11, 11]],
        '?' => &[[0, 0, 36, 10], [25, 10, 11, 20], [12, 30, 24, 10], [12, 40, 11, 15], [12, 66, 11, 11]],
        '(' => &[[8, 0, 12, 10], [2, 10, 9, 66], [8, 76, 12, 10]],
        ')' => &[[2, 0, 12, 10], [11, 10, 9, 66], [2, 76, 12, 10]],
        '—' => &[[0, 46, 90, 9]],
        'i' | 'j' => &[[2, 0, 11, 14], [2, 26, 11, 51]],
        'l' | 'I' | '1' | '|' => &[[2, 0, 11, 77]],
        'm' | 'w' | 'M' | 'W' => &[[0, 26, 10, 51], [28, 26, 10, 51], [56, 26, 10, 51], [0, 26, 66, 9]],
        'g' | 'p' | 'q' | 'y' => &[[0, 26, 10, 51], [32, 26, 10, 74], [0, 26, 42, 9]],
        // Filled, as the signs are that wait for "next".
        '▼' => &[[0, 30, 50, 40]],
        // Letters of a script without blanks: as wide as high, with a gap inside.
        '\u{3000}'..='\u{9fff}' if matches!(glyph, '。' | '、') => &[[4, 66, 14, 14], [60, 90, 1, 1]],
        '\u{3000}'..='\u{9fff}' => &[[4, 6, 9, 70], [36, 6, 9, 70], [68, 6, 9, 70], [36, 36, 41, 9]],
        _ if glyph.is_uppercase() || glyph.is_ascii_digit() || "bdfhkt".contains(glyph) => {
            &[[0, 0, 11, 77], [32, 26, 10, 51], [0, 40, 42, 9]]
        }
        _ => &[[0, 26, 10, 51], [30, 26, 10, 51], [0, 26, 40, 9]],
    }
}

/// Answers in the place of the networks, from what is written on the sheet that it was given last.
#[derive(Debug, Clone, Default)]
pub(crate) struct Knowing(Rc<RefCell<Known>>);

#[derive(Debug, Default)]
struct Known {
    sheet: Option<Sheet>,
    reads: usize,
    finds: usize,
    loses_blanks: bool,
}

impl Knowing {
    pub(crate) fn show(&self, sheet: &Sheet) {
        self.0.borrow_mut().sheet = Some(sheet.clone());
    }

    /// From now on it does not see blanks, as happens with slanted letters.
    pub(crate) fn lose_blanks(&self) {
        self.0.borrow_mut().loses_blanks = true;
    }

    /// How often it has been asked to read and to find since the last time this was asked.
    pub(crate) fn asked(&self) -> (usize, usize) {
        let mut known = self.0.borrow_mut();
        (std::mem::take(&mut known.reads), std::mem::take(&mut known.finds))
    }
}

impl Known {
    /// What is written on a picture that is the sheet, or was cut out of it.
    fn written(&self, picture: &Picture) -> Vec<Written> {
        let Some(sheet) = &self.sheet else { return Vec::new() };
        let (width, height) = (picture.width(), picture.height());
        let is_cut_there = |&(left, top): &(u32, u32)| {
            (0..height).all(|row| {
                let from = left as usize * PIXEL;
                sheet.picture.row(top + row)[from..].starts_with(picture.row(row))
            })
        };
        let places = (0..=sheet.picture.height() - height)
            .flat_map(|top| (0..=sheet.picture.width() - width).map(move |left| (left, top)));
        let Some((left, top)) = places.into_iter().find(is_cut_there) else { return Vec::new() };
        let is_in = |written: &&Written| {
            let area = written.area;
            area.left >= left
                && area.left + area.width <= left + width
                && area.top >= top
                && area.top + area.height <= top + height
        };
        let moved = |written: &Written| {
            let area =
                PixelArea { left: written.area.left - left, top: written.area.top - top, ..written.area };
            Written { area, ..*written }
        };
        sheet.written.iter().filter(is_in).map(moved).collect()
    }
}

impl Networks for Knowing {
    fn read(&mut self, picture: &Picture, area: PixelArea) -> Result<Reading, SightError> {
        let mut known = self.0.borrow_mut();
        known.reads += 1;
        let is_in = |written: &&Written| {
            let (x, y) =
                (written.area.left + written.area.width / 2, written.area.top + written.area.height / 2);
            (area.left..area.left + area.width).contains(&x)
                && (area.top..area.top + area.height).contains(&y)
        };
        let mut letters = Vec::new();
        for written in known.written(picture).iter().filter(is_in) {
            let middle = written.area.width as f32 / 2.0;
            let column = written.area.left as f32 + middle;
            if written.after_blank && !letters.is_empty() && !known.loses_blanks {
                letters.push(Letter { glyph: ' ', column: written.area.left as f32 - 4.0, confidence: 0.99 });
            }
            letters.push(Letter { glyph: written.glyph, column, confidence: 0.99 });
        }
        Ok(Reading { letters })
    }

    fn find(&mut self, picture: &Picture, _: usize) -> Result<Vec<Region>, SightError> {
        let mut known = self.0.borrow_mut();
        known.finds += 1;
        let mut lines: Vec<PixelArea> = Vec::new();
        for Written { area, glyph, .. } in &known.written(picture) {
            if *glyph == '▼' {
                continue;
            }
            let goes_on = |line: &&mut PixelArea| {
                let gap = area.left.saturating_sub(line.left + line.width);
                line.top == area.top && line.height == area.height && gap < area.height
            };
            match lines.last_mut().filter(goes_on) {
                Some(line) => line.width = area.left + area.width - line.left,
                None => lines.push(*area),
            }
        }
        // As the real one does it: a little wider and higher than the letters.
        let regions = lines.iter().map(|line| {
            let (width, height) = (line.width as f32, line.height as f32);
            Region {
                x: line.left as f32 + width / 2.0,
                y: line.top as f32 + height / 2.0,
                width: 0.6f32.mul_add(height, width),
                height: height * 1.28,
                lean: 0.0,
            }
        });
        Ok(regions.collect())
    }
}
