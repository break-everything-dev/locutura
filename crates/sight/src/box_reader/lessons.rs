//! What is learnt about a game while it is read: how its letters look, and what else is in the box.
//!
//! The detector sees text whatever it looks like, but it is slow. So it looks when nothing is known
//! yet, and from then on only at pages that are complete, to make sure that nothing was missed: words in
//! another colour, for instance.

use locutura_core::{Picture, PixelArea};
use tracing::debug;

use crate::SightError;
use crate::ink::{Finder, Ink, Style, Typing, USUAL_BLANK};
use crate::layout::{InBox, Kind, Row, is_title, without_buttons};
use crate::networks::{Networks, Region};
use crate::page::is_blankless;
use crate::style::{Blanks, learn_ink, learn_size};

/// The box is shrunk until its longer side has so many pixels. Letters stay large enough for the
/// detector even if the box is the whole screen.
const LONGEST: usize = 960;
/// Colours that letters can have at the same time. No game needs more, and each one costs time.
const MOST_INKS: usize = 4;

/// Learns, and remembers when it did.
#[derive(Debug, Default)]
pub(super) struct Lessons {
    blanks: Blanks,
    /// Pages that were checked in a row without finding anything new.
    quiet: u32,
    pages: u32,
    /// Pages on which the ink had gaps where the recogniser read blanks.
    good_pages: u32,
}

/// What a check has shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Checked {
    /// All text of the box is known.
    Fine,
    /// More can be seen than before. The same picture is worth another look.
    Learnt,
    /// The letters look so different that everything has to be learnt again.
    Strange,
}

/// What the first look at a box has shown.
#[derive(Debug)]
pub(super) struct Begun {
    pub(super) style: Style,
    pub(super) layout: InBox,
    /// Whether it seems to be the title of the game and not the story.
    pub(super) is_title: bool,
}

/// What a second look at letters has shown that make no sense.
#[derive(Debug)]
pub(super) enum Doubted {
    /// There is no text.
    Nothing,
    /// They look as it was thought. If they are read badly, it is not for that.
    Confirmed(InBox),
    /// They look different.
    Other(Style, InBox),
}

impl Lessons {
    /// Tries to learn how the letters look.
    pub(super) fn begin(
        &mut self,
        picture: &Picture,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<Option<Begun>, SightError> {
        let (regions, buttons) = without_buttons(networks.find(picture, LONGEST)?, picture.height() as f32);
        let Some(style) = learn(picture, &regions, finder) else { return Ok(None) };
        *self = Self::default();
        debug!(?style, "learnt how the letters look");
        Ok(Some(Begun { style, layout: InBox::of(&regions, buttons), is_title: is_title(&regions) }))
    }

    /// Looks again at letters of which no page has come. A style is only given up for one that fits this
    /// picture better. `is_proven` says that pages could be read with it.
    pub(super) fn doubt(
        picture: &Picture,
        style: &Style,
        is_proven: bool,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<Doubted, SightError> {
        /// So much better, from 0 to 1, another style has to fit than one that has proven itself.
        const BETTER: f32 = 0.1;
        /// So many blanks tell something.
        const TELLING: usize = 4;
        /// This part of the text at least is seen with the right style.
        const SEEN: f32 = 0.6;

        let (regions, buttons) = without_buttons(networks.find(picture, LONGEST)?, picture.height() as f32);
        let Some(now) = learn(picture, &regions, finder) else { return Ok(Doubted::Nothing) };
        let layout = InBox::of(&regions, buttons);
        let rows: Vec<Row> = regions.iter().filter(|region| region.is_level()).map(Row::from).collect();
        if !says_something(&rows, picture, networks)? {
            // Three dots, or something in the picture behind the box.
            return Ok(Doubted::Nothing);
        }
        let read = read_blanks(&rows, picture, style, networks)?;
        let is_alike = looks_like(&now, style);
        let fits = if read.iter().map(|(_, blanks)| blanks).sum::<usize>() < TELLING {
            // Too short to count blanks. Whoever sees the ink sees the letters.
            finder.find(picture, style, Typing::Rests);
            let width = rows.iter().map(Row::width).sum::<f32>();
            is_alike || (is_proven && ink_in(&rows, finder) as f32 > SEEN * width)
        } else {
            let (known, now) = (misfit(&read, picture, style, finder), misfit(&read, picture, &now, finder));
            debug!(known, now, "how well the styles fit");
            known < now + if is_proven || is_alike { BETTER } else { 0.0 }
        };
        if fits {
            return Ok(Doubted::Confirmed(layout));
        }
        debug!(?now, "the letters look different than was thought");
        Ok(Doubted::Other(now, layout))
    }

    /// Looks at a complete page with the detector: is there text that the finder has not seen? At first
    /// every page is checked. If nothing new turns up for a while, a few of them are enough.
    pub(super) fn check(
        &mut self,
        picture: &Picture,
        makes_sense: bool,
        style: &mut Style,
        layout: &mut InBox,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<Checked, SightError> {
        /// From then on every fourth page is checked.
        const SETTLED: u32 = 10;
        /// After so many pages on which the gaps fit the blanks, the colour is believed.
        const ENOUGH: u32 = 2;

        self.pages += 1;
        if !makes_sense {
            (self.quiet, self.good_pages) = (0, 0);
        }
        if self.quiet >= SETTLED && !self.pages.is_multiple_of(4) {
            return Ok(Checked::Fine);
        }
        let (regions, buttons) = without_buttons(networks.find(picture, LONGEST)?, picture.height() as f32);
        let Some((em, lines)) = learn_size(&regions) else { return Ok(Checked::Fine) };
        let rows: Vec<Row> = lines.iter().map(Row::from).collect();
        let mut learnt =
            self.good_pages < ENOUGH && self.look_again(picture, &regions, &rows, style, finder, networks)?;
        if !(0.75..1.34).contains(&(em / style.em)) {
            // The detector sometimes takes two lines for one.
            finder.find(picture, style, Typing::Rests);
            let runs_together = rows.iter().any(|line| {
                finder.bands().iter().filter(|band| shares(band.top, band.bottom, line)).count() > 1
            });
            debug!(em, known = style.em, runs_together, "the letters have another size");
            return Ok(if runs_together { Checked::Fine } else { Checked::Strange });
        }
        layout.follow(&regions, buttons);
        finder.find(picture, style, Typing::Rests);
        let lines: Vec<Row> =
            rows.into_iter().filter(|line| layout.kind(line, style.em) == Kind::Text).collect();
        let missed: Vec<Row> = lines.iter().flat_map(|line| missed(line, finder, style.em)).collect();
        let width = |rows: &[Row]| rows.iter().map(Row::width).sum::<f32>();
        if width(&missed) > 0.6 * width(&lines) {
            debug!(?missed, "most of the text cannot be seen");
            return Ok(Checked::Strange);
        }
        for place in missed {
            let Some(ink) = learn_marked_words(picture, place, style, finder, networks)? else { continue };
            // With a colour of the box, of a shadow or of the picture behind it, less would be seen than
            // before, or the words would run together.
            let line = lines.iter().find(|line| line.shared(&place) > 0.5 * place.height());
            let Some((line, area)) = line.and_then(|line| Some((line, line.area(picture)?))) else {
                continue;
            };
            let blanks = networks.read(picture, area)?.text().trim().matches(' ').count();
            let errors = gaps_against(blanks, line, picture, style, finder);
            let before = ink_in(&lines, finder);
            style.inks.push(ink);
            let fits = gaps_against(blanks, line, picture, style, finder) <= errors;
            let together = ink_in(&lines, finder);
            if fits && together > before {
                debug!(?ink, "learnt the colour of marked words");
                learnt = true;
                // If it shows nearly everything alone, the one before was that of a shadow.
                let alone = Style { inks: vec![ink], ..style.clone() };
                if gaps_against(blanks, line, picture, &alone, finder) <= errors
                    && ink_in(&lines, finder) * 10 > together * 9
                {
                    debug!("and it is the colour of all others as well");
                    style.inks = alone.inks;
                }
            } else {
                style.inks.pop();
            }
        }
        if !self.blanks.has_enough() {
            finder.find(picture, style, Typing::Rests);
            learnt |= self.learn_blanks(picture, &lines, style, finder, networks)?;
        }
        self.quiet = if learnt { 0 } else { self.quiet + 1 };
        Ok(if learnt { Checked::Learnt } else { Checked::Fine })
    }

    /// Learns once more from a complete page how the letters look, and keeps what fits it better. The
    /// first time there were only a few letters, and perhaps they were still fading in; or it was the
    /// colour of a shadow. Returns whether that has changed the style.
    fn look_again(
        &mut self,
        picture: &Picture,
        regions: &[Region],
        lines: &[Row],
        style: &mut Style,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<bool, SightError> {
        /// Up to this misfit a style is good, and differences below the second one mean nothing.
        const GOOD: f32 = 0.15;
        const SAME: f32 = 0.05;

        let read = read_blanks(lines, picture, style, networks)?;
        if read.is_empty() {
            return Ok(false);
        }
        let mut fit = misfit(&read, picture, style, finder);
        let mut learnt = false;
        if (fit > GOOD || self.pages == 1)
            && let Some(now) = learn(picture, regions, finder).filter(|now| !looks_like(now, style))
        {
            // A complete page is better evidence than the first letters were.
            let bonus = if self.pages == 1 { SAME } else { -SAME };
            let other = misfit(&read, picture, &now, finder);
            debug!(?now, fit, other, "the letters look different than they seemed at first");
            if other < fit + bonus {
                (style.em, style.inks, fit, learnt) = (now.em, now.inks, other, true);
            }
        }
        self.good_pages = if fit <= GOOD { self.good_pages + 1 } else { 0 };
        Ok(learnt)
    }

    /// Reads whole lines to learn how wide a blank is. Returns whether that has changed the style.
    fn learn_blanks(
        &mut self,
        picture: &Picture,
        lines: &[Row],
        style: &mut Style,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<bool, SightError> {
        let every_gap = Style { blank: 0.0, blankless: false, ..style.clone() };
        finder.find(picture, &every_gap, Typing::Rests);
        let (mut texts, mut added) = (String::new(), false);
        for line in lines.iter().filter(|line| line.width() > 3.0 * style.em) {
            let Some(band) = finder.bands().iter().find(|band| shares(band.top, band.bottom, line)) else {
                continue;
            };
            let Some(area) = line.area(picture) else { continue };
            let text = networks.read(picture, area)?.text();
            let gaps = finder.stretches(band).windows(2);
            let gaps = gaps.map(|two| (two[1].left - two[0].right) as f32 / style.em);
            self.blanks.add(gaps, text.trim().matches(' ').count());
            texts.push_str(&text);
            added = true;
        }
        let blankless = if added { is_blankless(&texts) } else { style.blankless };
        let blank = self.blanks.width().filter(|_| !blankless).unwrap_or(style.blank);
        let differs = blankless != style.blankless || (blank - style.blank).abs() > 0.02;
        if differs {
            debug!(blank, blankless, "learnt how wide a blank is");
            (style.blank, style.blankless) = (blank, blankless);
        }
        Ok(differs)
    }
}

/// Learns a style from what the detector has found, if that is more than a word or two.
fn learn(picture: &Picture, regions: &[Region], finder: &mut Finder) -> Option<Style> {
    /// The shortest text from which something can be learnt, in em.
    const SHORTEST: f32 = 3.0;

    let (em, lines) = learn_size(regions)?;
    if lines.iter().map(|line| line.width).sum::<f32>() < SHORTEST * em {
        return None;
    }
    let places: Vec<PixelArea> = lines.iter().filter_map(|line| line.area(picture)).collect();
    let ink = learn_ink(picture, &places, em, finder)?;
    Some(Style { em, inks: vec![ink], blank: USUAL_BLANK, blankless: false })
}

/// Whether letters of one style can be found with the other one.
fn looks_like(one: &Style, other: &Style) -> bool {
    !one.inks[0].is_other_than(other.inks[0]) && (0.9..1.1).contains(&(one.em / other.em))
}

/// Whether there are letters on any of these lines that can be read.
fn says_something(
    lines: &[Row],
    picture: &Picture,
    networks: &mut impl Networks,
) -> Result<bool, SightError> {
    const LETTERS: usize = 3;
    /// From 0 to 1.
    const LEGIBLE: f32 = 0.7;

    let mut longest: Vec<&Row> = lines.iter().collect();
    longest.sort_by(|one, other| other.width().total_cmp(&one.width()));
    for line in longest.into_iter().take(3) {
        let Some(area) = line.area(picture) else { continue };
        let reading = networks.read(picture, area)?;
        let letters = reading.letters.iter().filter(|letter| letter.glyph.is_alphanumeric()).count();
        if letters >= LETTERS && reading.confidence() >= LEGIBLE {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How many blanks the recogniser sees in a few lines that are long enough to tell.
fn read_blanks(
    lines: &[Row],
    picture: &Picture,
    style: &Style,
    networks: &mut impl Networks,
) -> Result<Vec<(Row, usize)>, SightError> {
    let mut read = Vec::new();
    for line in lines.iter().filter(|line| line.width() > 6.0 * style.em).take(3) {
        let Some(area) = line.area(picture) else { continue };
        read.push((*line, networks.read(picture, area)?.text().trim().matches(' ').count()));
    }
    Ok(read)
}

/// Which part of the blanks in some lines has no gap in the ink, or the other way round, whatever is a
/// blank in this font. With the colour of an outline or a shadow it is a large one.
pub(super) fn misfit(lines: &[(Row, usize)], picture: &Picture, style: &Style, finder: &mut Finder) -> f32 {
    /// Borders between the gaps in words and those between them, in em.
    const BORDERS: [f32; 5] = [0.17, 0.24, 0.33, 0.5, 0.8];

    let every_gap = Style { blank: 0.0, blankless: false, ..style.clone() };
    finder.find(picture, &every_gap, Typing::Rests);
    let mut wrong = [0; BORDERS.len()];
    for (line, blanks) in lines {
        let band = finder.bands().iter().find(|band| shares(band.top, band.bottom, line));
        let gaps = |border: f32| {
            let gaps = band.map(|band| finder.stretches(band).windows(2)).into_iter().flatten();
            gaps.filter(|two| (two[1].left - two[0].right) as f32 > border * style.em).count()
        };
        // Letters that are missing at an end leave no gap.
        let ink = band.and_then(|band| finder.stretches(band).first().zip(finder.stretches(band).last()));
        let seen = ink.map_or(0.0, |(first, last)| (last.right - first.left) as f32);
        let missing = ((line.width() - seen).max(0.0) / (3.0 * style.em)) as usize;
        for (wrong, border) in wrong.iter_mut().zip(BORDERS) {
            *wrong += gaps(border).abs_diff(*blanks) + missing;
        }
    }
    let all: usize = lines.iter().map(|(_, blanks)| blanks + 1).sum();
    wrong.into_iter().min().unwrap_or(0) as f32 / all.max(1) as f32
}

/// By how many the wide gaps in a line differ from the blanks that the recogniser has read in it.
fn gaps_against(blanks: usize, line: &Row, picture: &Picture, style: &Style, finder: &mut Finder) -> usize {
    finder.find(picture, style, Typing::Rests);
    let Some(band) = finder.bands().iter().find(|band| shares(band.top, band.bottom, line)) else {
        return usize::MAX;
    };
    let gaps = finder.stretches(band).windows(2).map(|two| (two[1].left - two[0].right) as f32);
    gaps.filter(|&gap| gap > 0.9 * USUAL_BLANK * style.em).count().abs_diff(blanks)
}

/// How many columns of some lines have ink. Lines that have run together do not count.
fn ink_in(lines: &[Row], finder: &Finder) -> u32 {
    let of = |line: &Row| -> u32 {
        let bands = finder.bands().iter().filter(|band| shares(band.top, band.bottom, line));
        let bands = bands.filter(|band| ((band.bottom - band.top) as f32) < 1.3 * line.height());
        bands.flat_map(|band| finder.stretches(band)).map(|stretch| stretch.width()).sum()
    };
    lines.iter().map(of).sum()
}

/// Learns the colour of words that the finder does not see, if they are words.
fn learn_marked_words(
    picture: &Picture,
    place: Row,
    style: &Style,
    finder: &mut Finder,
    networks: &mut impl Networks,
) -> Result<Option<Ink>, SightError> {
    /// The picture behind the box sometimes looks like letters, but hardly ever this much.
    const LEGIBLE: f32 = 0.8;

    let Some(area) = place.area(picture).filter(|_| style.inks.len() < MOST_INKS) else { return Ok(None) };
    let reading = networks.read(picture, area)?;
    let letters = reading.letters.iter().filter(|letter| letter.glyph.is_alphanumeric()).count();
    if letters < 2 || reading.confidence() < LEGIBLE {
        return Ok(None);
    }
    // Only the surroundings of the words are looked at, so that nothing else has a say.
    let air = 0.6 * style.em;
    let around = Row {
        left: place.left - air,
        top: place.top - air,
        right: place.right + air,
        bottom: place.bottom + air,
    };
    let Some(around) = around.area(picture) else { return Ok(None) };
    let part = picture.part(around);
    let inside = PixelArea { left: area.left - around.left, top: area.top - around.top, ..area };
    let ink = learn_ink(&part, &[inside], style.em, finder);
    let is_new = |ink: &Ink| style.inks.iter().all(|known| known.is_other_than(*ink));
    Ok(ink.filter(is_new))
}

/// The parts of a line of the detector in which the finder has seen nothing.
fn missed(line: &Row, finder: &Finder, em: f32) -> Vec<Row> {
    /// Narrower parts, in em, are blanks and the edges of rectangles.
    const NARROW: f32 = 1.2;
    /// The detector's rectangles are wider than the letters in them.
    const RIM: f32 = 0.4;

    let bands = finder.bands().iter().filter(|band| shares(band.top, band.bottom, line));
    let ink = bands.flat_map(|band| finder.stretches(band)).map(|ink| (ink.left as f32, ink.right as f32));
    let mut ink: Vec<_> = ink.filter(|ink| ink.0 < line.right && ink.1 > line.left).collect();
    ink.push((line.right - RIM * em, line.right));
    ink.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut parts = Vec::new();
    let mut from = line.left + RIM * em;
    for (left, right) in ink {
        if left - from > NARROW * em {
            parts.push(Row { left: from, right: left, ..*line });
        }
        from = from.max(right);
    }
    parts
}

/// Whether rows of ink lie mostly in a line.
fn shares(top: u32, bottom: u32, line: &Row) -> bool {
    let (top, bottom) = (top as f32, bottom as f32);
    line.bottom.min(bottom) - line.top.max(top) > 0.5 * (bottom - top)
}
