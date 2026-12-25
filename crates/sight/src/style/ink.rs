use locutura_core::{PIXEL, Picture, PixelArea};

use super::colours::{Bin, Colour, SAME, distance, frequent, of, rows};
use crate::ink::{Finder, Ink, Style, TOLERANCE, Typing, USUAL_BLANK};

/// Finds out which colour the letters have that stand in some places of a picture.
///
/// Many colours of a line form thin strokes: the letters, their outline, the mixture of both at their
/// rims. So each candidate is tried: with the right one the finder sees lines where the detector has
/// seen them, and nowhere else. Between letters and their outline that does not decide, but only one of
/// the two has the other on both sides.
pub(crate) fn learn_ink(
    picture: &Picture,
    places: &[PixelArea],
    em: f32,
    finder: &mut Finder,
) -> Option<Ink> {
    /// How many candidates are tried.
    const TRIED: usize = 5;

    let colours = frequent(picture, places);
    let line = Lines { picture, places, em };
    let mut candidates: Vec<_> =
        colours.iter().map(|&colour| (line.looks_like_strokes(colour), colour)).collect();
    candidates.retain(|(strokes, _)| *strokes > 0.0);
    candidates.sort_by(|one, other| other.0.total_cmp(&one.0));
    candidates
        .iter()
        .take(TRIED)
        .filter_map(|&(_, colour)| line.purest(colour, &colours))
        .flat_map(|colour| line.inks(colour, &colours))
        .map(|(ink, inside)| (line.grade(ink, inside, finder), ink))
        .max_by(|one, other| one.0.total_cmp(&other.0))
        .map(|(_, ink)| ink)
}

/// The places with text, and how large it is.
struct Lines<'a> {
    picture: &'a Picture,
    places: &'a [PixelArea],
    em: f32,
}

impl Lines<'_> {
    /// How much of the places is covered by short runs of a colour. Surfaces make long ones, and what
    /// belongs to the picture behind the text runs over the edges of the places.
    fn looks_like_strokes(&self, colour: Colour) -> f32 {
        let longest = (0.4 * self.em) as usize;
        let (mut all, mut covered, mut short, mut at_edges, mut edges) = (0, 0, 0, 0, 0);
        for row in rows(self.picture, self.places) {
            all += row.len();
            edges += 2;
            for (begin, end) in runs(row, colour) {
                covered += end - begin;
                short += if end - begin <= longest { end - begin } else { 0 };
                at_edges += usize::from(begin == 0) + usize::from(end == row.len());
            }
        }
        if short == 0 {
            return 0.0;
        }
        let (all, covered, short) = (all as f32, covered as f32, short as f32);
        // Letters never cover half of a line.
        let crowded = if covered < 0.45 * all { 1.0 } else { 0.2 };
        short / all * (short / covered) * crowded * (-3.0 * at_edges as f32 / edges as f32).exp()
    }

    /// At the rims of letters their colour is mixed with what is behind them, and of thin letters there
    /// is hardly anything but rims. So this goes on from the ground through the colour, to where it ends.
    fn purest(&self, colour: Colour, frequent: &[Colour]) -> Option<Colour> {
        /// Farther than this from the way there, a pixel is something else.
        const ASIDE: f32 = 28.0;

        let ground = *frequent.iter().find(|&&other| distance(other, colour) > 60)?;
        let way: [f32; 3] = std::array::from_fn(|part| f32::from(colour[part]) - f32::from(ground[part]));
        let length = way.iter().map(|part| part * part).sum::<f32>().sqrt();
        // How far along the way each pixel is, in 64 steps up to twice the length.
        let mut steps = vec![Bin::default(); 64];
        for pixel in rows(self.picture, self.places).flatten() {
            let from: [f32; 3] = std::array::from_fn(|part| f32::from(pixel[part]) - f32::from(ground[part]));
            let along = (0..3).map(|part| from[part] * way[part]).sum::<f32>() / (length * length);
            let aside = (0..3).map(|part| (along * way[part] - from[part]).abs()).fold(0.0, f32::max);
            if along > 0.8 && aside < ASIDE {
                steps[((along * 32.0) as usize).min(63)].add(*pixel);
            }
        }
        let farthest = steps.iter().map(|step| step.count).sum::<usize>() * 3 / 10;
        let mut counted = 0;
        // The middle of the farthest third.
        steps
            .iter()
            .rev()
            .find(|step| {
                counted += step.count;
                step.count > 0 && counted * 2 >= farthest
            })
            .map(Bin::average)
    }

    /// The colour as an ink, once without and, if something surrounds it, once with an outline. Also how
    /// much of it is surrounded, from 0 to 1.
    fn inks(&self, colour: Colour, frequent: &[Colour]) -> impl Iterator<Item = (Ink, f32)> {
        let beside = self.beside(colour);
        let inside = beside.map_or(0.0, |beside| self.inside(colour, beside));
        let contrast = beside.map_or(255, |beside| distance(colour, beside));
        let loose = (0.55 * f32::from(contrast)).min(140.0) as u8;
        let outlines = [None, beside.filter(|_| inside > 0.75)];
        let count = if outlines[1].is_some() { 2 } else { 1 };
        // Behind letters with an outline may be anything, also what is nearly as bright as they are. What
        // surrounds the letters but is rare in the box is an outline, too.
        let on_box =
            beside.is_none_or(|beside| frequent.first().is_none_or(|&ground| distance(ground, beside) <= 60));
        let loose =
            move |outline: Option<Colour>| if outline.is_some() || !on_box { TOLERANCE } else { loose };
        let ink = move |outline| Ink { colour, loose: loose(outline), outline };
        outlines.into_iter().take(count).map(move |outline| (ink(outline), inside))
    }

    /// What stands right beside the strokes of a colour: their outline if they have one, else the box.
    fn beside(&self, colour: Colour) -> Option<Colour> {
        let reach = ((0.09 * self.em).round() as usize).max(2);
        let mut bins = vec![Bin::default(); 1 << 9];
        for row in rows(self.picture, self.places) {
            for (begin, end) in runs(row, colour) {
                // The pixel next to the stroke is a mixture of both.
                let left = begin.saturating_sub(reach)..begin.saturating_sub(1);
                let right = (end + 1).min(row.len())..(end + reach).min(row.len());
                for pixel in row[left].iter().chain(&row[right.start.min(right.end)..right.end]) {
                    if distance(of(*pixel), colour) > SAME {
                        let bin = pixel[..3].iter().fold(0, |bin, part| bin << 3 | usize::from(part >> 5));
                        bins[bin].add(*pixel);
                    }
                }
            }
        }
        bins.iter().max_by_key(|bin| bin.count).filter(|bin| bin.count > 0).map(Bin::average)
    }

    /// How many of the short runs of a colour have another one on both sides, from 0 to 1.
    fn inside(&self, colour: Colour, other: Colour) -> f32 {
        let reach = ((0.14 * self.em).round() as usize).max(2);
        let longest = (0.45 * self.em) as usize;
        let is_other = |side: &[[u8; PIXEL]]| side.iter().any(|&pixel| distance(of(pixel), other) <= 60);
        let (mut all, mut inside) = (0, 0);
        for row in rows(self.picture, self.places) {
            for (begin, end) in runs(row, colour).filter(|(begin, end)| end - begin <= longest) {
                let left = &row[begin.saturating_sub(reach)..begin];
                let right = &row[end..(end + reach).min(row.len())];
                all += 1;
                inside += usize::from(is_other(left) && is_other(right));
            }
        }
        inside as f32 / all.max(1) as f32
    }

    /// How well the finder sees with an ink what the detector has seen. The higher the better.
    fn grade(&self, ink: Ink, inside: f32, finder: &mut Finder) -> f32 {
        let style = Style { em: self.em, inks: vec![ink], blank: USUAL_BLANK, blankless: false };
        finder.find(self.picture, &style, Typing::Rests);
        let mut hits = 0.0;
        let mut strange = 0;
        for band in finder.bands() {
            let stretches = finder.stretches(band);
            let (left, right) = (stretches[0].left as f32, stretches[stretches.len() - 1].right as f32);
            if right - left < 0.9 * self.em {
                continue;
            }
            let height = (band.bottom - band.top) as f32;
            let fits = |place: &&PixelArea| {
                let shared =
                    band.bottom.min(place.top + place.height).saturating_sub(band.top.max(place.top));
                shared as f32 > 0.55 * height && height < 1.9 * self.em
            };
            let Some(place) = self.places.iter().find(fits) else {
                strange += 1;
                continue;
            };
            // The places are a little wider than the letters in them.
            let (from, to) = (place.left as f32, (place.left + place.width) as f32);
            let off = (left - 0.15 * self.em - from).abs() + (right + 0.15 * self.em - to).abs();
            hits += 1.0 - (off / (3.0 * self.em)).min(1.0);
        }
        let lines = self.places.len() as f32;
        // If all else is equal, the outline helps against pictures that will be behind other pages.
        let outlined = if ink.outline.is_some() { 0.02 } else { 0.0 };
        let contrast = f32::from(ink.loose) / 140.0;
        hits - 0.5 * strange as f32 + lines * (inside + 0.1 * contrast) + outlined
    }
}

/// Where a colour begins and ends in a row.
fn runs(row: &[[u8; PIXEL]], colour: Colour) -> impl Iterator<Item = (usize, usize)> {
    let is_near = move |pixel: &[u8; PIXEL]| distance(of(*pixel), colour) <= SAME;
    let mut at = 0;
    std::iter::from_fn(move || {
        let begin = at + row[at..].iter().position(is_near)?;
        let end = row[begin..].iter().position(|pixel| !is_near(pixel)).map_or(row.len(), |run| begin + run);
        at = end;
        Some((begin, end))
    })
}
