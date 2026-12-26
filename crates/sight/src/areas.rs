use std::path::Path;

use locutura_core::{Area, Areas, Picture};
use locutura_onnx::Runtime;

use crate::SightError;
use crate::layout::{Row, Stack, rows, stacks};
use crate::networks::{Detector, Region};

/// Finds the text box of a game and the name plate on a picture of the whole game.
///
/// It proposes; the player decides. What it knows is how such games are made: the text stands in the
/// lower part, is larger than menus, and its lines begin at the same place.
#[derive(Debug)]
pub struct AreaFinder {
    detector: Detector,
}

/// Where the text box seems to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proposal {
    /// The text box, and the name plate if there is one. Not approved.
    pub areas: Areas,
    /// How likely it is to be right, from 0 to 1.
    pub confidence: f32,
}

/// The picture is shrunk until its longer side has so many pixels. At less, the letters of a text on a
/// large screen begin to melt.
const LONGEST: usize = 960;

impl AreaFinder {
    /// Loads the network that finds text, [`crate::models::DETECTOR`].
    pub fn open(runtime: &Runtime, detector: &Path) -> Result<Self, SightError> {
        Ok(Self { detector: Detector::open(runtime, detector)? })
    }

    /// Looks for the text box. The picture should show a complete text.
    pub fn find(&mut self, picture: &Picture) -> Result<Option<Proposal>, SightError> {
        let regions = self.detector.find(picture, LONGEST)?;
        Ok(propose(&regions, picture.width() as f32, picture.height() as f32))
    }
}

/// Decides which of the texts on a picture is the one in the box.
fn propose(regions: &[Region], width: f32, height: f32) -> Option<Proposal> {
    let rows = rows(regions);
    let mut stacks: Vec<_> =
        stacks(&rows).into_iter().map(|stack| (likelihood(&stack, width, height), stack)).collect();
    stacks.sort_by(|one, other| other.0.total_cmp(&one.0));
    let mut stacks = stacks.into_iter();
    let (best, mut text) = stacks.next()?;
    let second = stacks.next().map_or(0.0, |(likelihood, _)| likelihood);
    let letters = text.height();
    let inside = text.take_name();
    let name = inside.or_else(|| name_above(&rows, &text));
    let menu = rows.iter().filter(|row| row.top > text.bottom() && row.height() < 0.75 * letters);
    let floor = menu.map(|row| row.top - 0.05 * letters).fold(height, f32::min);
    let area = room_for(&text, name.as_ref(), floor, width);
    let as_area = |row: Row| {
        Area::new(row.left / width, row.top / height, row.width() / width, row.height() / height).ok()
    };
    let areas = Areas {
        text: Some(as_area(area)?),
        name: name.and_then(|name| as_area(plate(name))),
        ..Areas::default()
    };
    // A text of several lines at the usual place, with nothing else that could be one, is certain.
    let clear = best / (best + second);
    let confidence = (0.5 * clear + 0.9 * best.min(0.5)).min(1.0);
    Some(Proposal { areas, confidence })
}

/// How much a stack of lines looks like the text of the story.
fn likelihood(stack: &Stack, width: f32, height: f32) -> f32 {
    /// Letters below this part of the height of the screen are those of menus.
    const SMALL: f32 = 0.014 * 1.25;
    /// Below this line, from the top, most games have their box.
    const LOWER_PART: f32 = 0.62;

    let middle = stack.rows.iter().map(Row::centre).sum::<f32>() / stack.rows.len() as f32;
    let lines = 0.35f32.mul_add((stack.rows.len() - 1) as f32, 1.0);
    let place = if middle > LOWER_PART * height { 1.0 } else { 0.25 };
    let size = if stack.height() < SMALL * height { 0.15 } else { 1.0 };
    (stack.right() - stack.left()) / width * lines * place * size
}

/// The nearest short line above a text.
fn name_above(rows: &[Row], text: &Stack) -> Option<Row> {
    let height = text.height();
    let begins = text.rows[0];
    let is_name = |row: &&Row| {
        !text.rows.contains(row)
            && (0.0..3.0 * height).contains(&(begins.top - row.centre()))
            && row.width() < 16.0 * height
            && (0.5..2.2).contains(&(row.height() / height))
            && (-7.0 * height..8.0 * height).contains(&(row.left - begins.left))
    };
    rows.iter().filter(is_name).max_by(|one, other| one.top.total_cmp(&other.top)).copied()
}

/// The place in which the text may stand on other pages: with more lines, and with longer ones. Better
/// too large than too small, because the reader leaves out what is no text.
fn room_for(text: &Stack, name: Option<&Row>, floor: f32, width: f32) -> Row {
    /// Lines are broken where the next word does not fit. So the longest may be a long word short.
    const WORD: f32 = 5.0;
    /// Games show three or four lines, seldom more.
    const LINES: f32 = 5.2;

    let height = text.height();
    let (left, right) = if text.is_centred() {
        let widest = text.rows.iter().map(Row::width).fold(0.0, f32::max);
        let half = WORD.mul_add(height, widest / 2.0);
        let middle = text.rows[0].middle();
        (middle - half, middle + half)
    } else {
        // Most boxes stand in the middle of the screen, with the same margin on both sides.
        let mirrored = 0.5f32.mul_add(height, width - text.left());
        (0.8f32.mul_add(-height, text.left()), WORD.mul_add(height, text.right()).max(mirrored))
    };
    let mut top = 0.3f32.mul_add(-height, text.top());
    if let Some(name) = name.filter(|name| name.bottom < text.top() + 0.5 * height) {
        top = top.max(0.12f32.mul_add(-height, name.bottom));
    }
    let bottom = LINES.mul_add(height, text.top()).max(0.5f32.mul_add(height, text.bottom())).min(floor);
    Row { left: left.max(0.0), top: top.max(0.0), right: right.min(width), bottom }
}

/// The place in which other names stand as well.
fn plate(name: Row) -> Row {
    let height = name.height();
    Row {
        left: 0.4f32.mul_add(-height, name.left),
        top: 0.15f32.mul_add(-height, name.top),
        right: name.right.max(9.0f32.mul_add(height, name.left)),
        bottom: 0.15f32.mul_add(height, name.bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 1920.0;
    const HEIGHT: f32 = 1080.0;

    fn region(left: f32, top: f32, width: f32, height: f32) -> Region {
        Region { x: left + width / 2.0, y: top + height / 2.0, width, height, lean: 0.0 }
    }

    fn holds(area: Option<Area>, left: f32, top: f32, right: f32, bottom: f32) -> bool {
        let area = area.unwrap();
        area.left() * WIDTH <= left
            && area.top() * HEIGHT <= top
            && (area.left() + area.width()) * WIDTH >= right
            && (area.top() + area.height()) * HEIGHT >= bottom
    }

    #[test]
    fn the_text_is_found_between_menus_and_titles() {
        let found = propose(
            &[
                region(20.0, 15.0, 300.0, 24.0),
                region(300.0, 760.0, 160.0, 42.0),
                region(310.0, 820.0, 1200.0, 42.0),
                region(310.0, 872.0, 700.0, 42.0),
                region(600.0, 1040.0, 700.0, 18.0),
            ],
            WIDTH,
            HEIGHT,
        )
        .unwrap();
        let text = found.areas.text;
        assert!(holds(text, 310.0, 820.0, 1600.0, 1030.0), "{text:?}");
        assert!(text.unwrap().top() * HEIGHT > 780.0, "the name stays outside");
        assert!((text.unwrap().top() + text.unwrap().height()) * HEIGHT < 1041.0, "and so does the menu");
        assert!(holds(found.areas.name, 300.0, 760.0, 600.0, 800.0), "with room for longer names");
        assert!(found.confidence > 0.8, "{found:?}");
        assert!(!found.areas.approved);
    }

    #[test]
    fn centred_text_has_room_on_both_sides() {
        let lines = [region(560.0, 820.0, 800.0, 42.0), region(760.0, 872.0, 400.0, 42.0)];
        let found = propose(&lines, WIDTH, HEIGHT).unwrap();
        assert!(holds(found.areas.text, 400.0, 820.0, 1500.0, 960.0), "{found:?}");
        assert_eq!(found.areas.name, None);
    }

    #[test]
    fn a_screen_full_of_text_is_a_box_too() {
        let lines: Vec<_> =
            (0..12).map(|line| region(200.0, 100.0 + 60.0 * line as f32, 1400.0, 42.0)).collect();
        let found = propose(&lines, WIDTH, HEIGHT).unwrap();
        assert!(holds(found.areas.text, 200.0, 100.0, 1600.0, 802.0), "{found:?}");
    }

    #[test]
    fn a_menu_alone_is_hardly_a_box() {
        let found = propose(&[region(20.0, 15.0, 300.0, 24.0)], WIDTH, HEIGHT).unwrap();
        assert!(found.confidence < 0.55, "{found:?}");
        assert_eq!(propose(&[], WIDTH, HEIGHT), None);
    }
}
