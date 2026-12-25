//! Letters: which ones stand where, and their outlines.

use std::collections::HashMap;

use skrifa::{
    FontRef, GlyphId, MetadataProvider, Tag,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    raw::{
        ReadError, TableProvider,
        tables::gpos::{PairPos, PositionSubtables},
    },
};
use tiny_skia::{Path, PathBuilder};

use crate::Typeface;

const ROUND: &[u8] = include_bytes!("../assets/fonts/Nunito-SemiBold.ttf");
const BOOK: &[u8] = include_bytes!("../assets/fonts/Literata-Medium.ttf");

/// A font whose measures are fractions of the size of its letters.
pub struct Font {
    file: FontRef<'static>,
    /// Which pairs of letters stand closer together or further apart than their widths say.
    pairs: Vec<PairPos<'static>>,
    /// How much a unit of the font is of the size of its letters.
    unit: f32,
    outlines: HashMap<GlyphId, Option<Path>>,
}

/// A line that has been broken where the box ends.
#[derive(Debug, Clone, PartialEq)]
pub struct SetLine {
    /// Its letters and spaces, without the space at which it was broken.
    pub letters: Vec<SetLetter>,
}

/// A letter in its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetLetter {
    /// The letter.
    pub letter: char,
    /// How many letters of the whole text come before it.
    pub index: usize,
    /// Its left edge, from the beginning of the line.
    pub left: f32,
    /// Where the next one begins.
    pub right: f32,
}

impl Font {
    /// One of the two fonts.
    ///
    /// # Panics
    /// Never: the fonts are a part of the program and every test reads them.
    #[expect(clippy::expect_used, reason = "the fonts are a part of the program and every test reads them")]
    pub fn new(typeface: Typeface) -> Self {
        let bytes = match typeface {
            Typeface::Round => ROUND,
            Typeface::Book => BOOK,
        };
        let font = FontRef::new(bytes).expect("the font of the test kit is well-formed");
        let unit = 1.0 / f32::from(font.head().expect("every font has a head").units_per_em());
        let pairs = pairs_of(&font).unwrap_or_default();
        Self { file: font, pairs, unit, outlines: HashMap::new() }
    }

    /// From the top of the tallest letter down to the line on which letters stand.
    pub fn ascent(&self) -> f32 {
        self.file.metrics(Size::new(1.0), LocationRef::default()).ascent
    }

    /// From there to the lowest point of letters such as g, as a positive number.
    pub fn descent(&self) -> f32 {
        -self.file.metrics(Size::new(1.0), LocationRef::default()).descent
    }

    /// The outline of a letter, standing on zero, with a size of 1. Spaces have none.
    pub fn outline(&mut self, letter: char) -> Option<&Path> {
        let glyph = self.glyph(letter);
        self.outlines
            .entry(glyph)
            .or_insert_with(|| {
                let mut pen = Pen(PathBuilder::new());
                let how = DrawSettings::unhinted(Size::new(1.0), LocationRef::default());
                self.file.outline_glyphs().get(glyph)?.draw(how, &mut pen).ok()?;
                pen.0.finish()
            })
            .as_ref()
    }

    /// Breaks a text into lines that are no wider than that.
    pub fn set(&self, text: &str, size: f32, widest: f32) -> Vec<SetLine> {
        let widths = self.file.glyph_metrics(Size::new(size), LocationRef::default());
        let mut lines = Vec::new();
        let mut line: Vec<SetLetter> = Vec::new();
        let (mut at, mut before) = (0.0, None);
        for (index, letter) in text.chars().enumerate() {
            let glyph = self.glyph(letter);
            let left = at + before.map_or(0.0, |before| self.kerning(before, glyph)) * size;
            let right = left + widths.advance_width(glyph).unwrap_or(0.0);
            line.push(SetLetter { letter, index, left, right });
            (at, before) = (right, Some(glyph));
            if right > widest
                && letter != ' '
                && let Some(space) = line.iter().rposition(|set| set.letter == ' ')
            {
                let mut rest = line.split_off(space + 1);
                line.pop();
                let start = rest.first().map_or(0.0, |first| first.left);
                for set in &mut rest {
                    set.left -= start;
                    set.right -= start;
                }
                at -= start;
                lines.push(SetLine { letters: std::mem::replace(&mut line, rest) });
            }
        }
        lines.push(SetLine { letters: line });
        lines
    }

    fn glyph(&self, letter: char) -> GlyphId {
        self.file.charmap().map(letter).unwrap_or_default()
    }

    /// How much closer together (or further apart) two letters stand than their widths say.
    fn kerning(&self, left: GlyphId, right: GlyphId) -> f32 {
        let closer = self.pairs.iter().find_map(|pairs| advance(pairs, left, right).ok().flatten());
        closer.map_or(0.0, |units| f32::from(units) * self.unit)
    }
}

/// The tables in which a font says how pairs of letters are kerned.
fn pairs_of(font: &FontRef<'static>) -> Result<Vec<PairPos<'static>>, ReadError> {
    let table = font.gpos()?;
    let (features, lookups) = (table.feature_list()?, table.lookup_list()?);
    let mut pairs = Vec::new();
    for record in features.feature_records().iter().filter(|record| record.feature_tag() == Tag::new(b"kern"))
    {
        for index in record.feature(features.offset_data())?.lookup_list_indices() {
            if let PositionSubtables::Pair(tables) = lookups.lookups().get(index.get().into())?.subtables()? {
                pairs.extend(tables.iter().flatten());
            }
        }
    }
    Ok(pairs)
}

/// How far the second letter is moved after the first, in units of the font. Nothing if this table does
/// not know the pair.
fn advance(pairs: &PairPos<'_>, left: GlyphId, right: GlyphId) -> Result<Option<i16>, ReadError> {
    match pairs {
        PairPos::Format1(pairs) => {
            let Some(first) = pairs.coverage()?.get(left) else { return Ok(None) };
            let set = pairs.pair_sets().get(first as usize)?;
            let mut records = set.pair_value_records().iter().flatten();
            Ok(records
                .find(|pair| pair.second_glyph() == right)
                .and_then(|pair| pair.value_record1().x_advance()))
        }
        PairPos::Format2(pairs) => {
            if pairs.coverage()?.get(left).is_none() {
                return Ok(None);
            }
            let (first, second) = (pairs.class_def1()?.get(left), pairs.class_def2()?.get(right));
            let row = pairs.class1_records().get(first as usize)?;
            Ok(row.class2_records().get(second as usize)?.value_record1().x_advance())
        }
        // For fonts with more than 65,536 letters.
        PairPos::Format3(_) | PairPos::Format4(_) => Ok(None),
    }
}

/// Turns the outline of a font, where up is up, into one of a picture, where up is less.
struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, -y1, x, -y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, -y1, x2, -y2, x, -y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(line: &SetLine) -> String {
        line.letters.iter().map(|set| set.letter).collect()
    }

    #[test]
    fn lines_break_between_words_and_begin_at_the_left() {
        let font = Font::new(Typeface::Round);
        let lines = font.set("The lamp went out over the harbour", 10.0, 80.0);
        assert!(lines.len() > 1);
        assert_eq!(
            lines.iter().map(written).collect::<Vec<_>>().join(" "),
            "The lamp went out over the harbour"
        );
        for line in &lines {
            assert!(line.letters[0].left.abs() < 0.001 && line.letters.last().unwrap().right <= 80.0);
        }
    }

    #[test]
    fn a_word_that_is_too_long_stays_whole() {
        let font = Font::new(Typeface::Book);
        assert_eq!(font.set("Aaaaaaaaaaaaaaaargh", 10.0, 20.0).len(), 1);
    }

    #[test]
    fn letters_that_lean_towards_each_other_stand_closer() {
        for typeface in [Typeface::Round, Typeface::Book] {
            let font = Font::new(typeface);
            assert!(font.kerning(font.glyph('A'), font.glyph('V')) < 0.0, "{typeface:?}");
            assert!(font.kerning(font.glyph('n'), font.glyph('n')).abs() < 0.01, "{typeface:?}");
        }
    }
}
