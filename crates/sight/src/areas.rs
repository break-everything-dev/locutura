use std::path::Path;

use locutura_core::{Area, Areas, Picture};
use locutura_onnx::Runtime;

use crate::SightError;
use crate::layout::{Row, Stack, has_menu, page_of_text, rows, stacks};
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
    /// Whether the text fills the screen like the page of a book, to which line after line is added. Then
    /// there is no box and no name plate, and all of it is the telling of the story.
    pub is_page: bool,
}

/// The picture is shrunk until its longer side has so many pixels. At less, the letters of a text on a
/// large screen begin to melt.
const LONGEST: usize = 960;

impl AreaFinder {
    /// Loads the network that finds text, [`crate::models::DETECTOR`].
    pub fn open(runtime: &Runtime, detector: &Path) -> Result<Self, SightError> {
        Ok(Self { detector: Detector::open(runtime, detector)? })
    }

    /// Looks for the text box. The picture should show a complete text. Nothing if there is no text that
    /// could be the story, or if a menu lies on the picture.
    pub fn find(&mut self, picture: &Picture) -> Result<Option<Proposal>, SightError> {
        let regions = self.detector.find(picture, LONGEST)?;
        Ok(propose(&regions, picture.width() as f32, picture.height() as f32))
    }

    /// Looks for a box that is clearly better than the one that is used now. Nothing as long as that one
    /// holds the text and the name of this picture and no buttons, so that a box that works stays.
    pub fn find_better(&mut self, picture: &Picture, now: &Areas) -> Result<Option<Proposal>, SightError> {
        let regions = self.detector.find(picture, LONGEST)?;
        let (width, height) = (picture.width() as f32, picture.height() as f32);
        Ok(better(&regions, width, height, now))
    }
}

/// Below this, as a part of the height of the screen, stand rows of buttons and notes, but no story.
const FOOT: f32 = 0.955;
/// No proposal reaches further down, because the detector does not see pale buttons every time.
const LOWEST: f32 = 0.965;

/// Decides which of the texts on a picture is the one in the box.
fn propose(regions: &[Region], width: f32, height: f32) -> Option<Proposal> {
    let rows = rows(regions);
    if has_menu(&rows, height) {
        return None;
    }
    if let Some(page) = page_of_text(&rows, width, height) {
        let area = as_area(page, width, height)?;
        let areas = Areas { text: Some(area), name: None, ..Areas::default() };
        return Some(Proposal { areas, confidence: 0.9, is_page: true });
    }
    let mut stacks: Vec<_> =
        stacks(&rows).into_iter().map(|stack| (likelihood(&stack, width, height), stack)).collect();
    stacks.sort_by(|one, other| other.0.total_cmp(&one.0));
    let mut stacks = stacks.into_iter();
    let (best, mut text) = stacks.next().filter(|(likelihood, _)| *likelihood > 0.0)?;
    let second = stacks.next().map_or(0.0, |(likelihood, _)| likelihood);
    let letters = text.height();
    let inside = text.take_name();
    let name = inside.or_else(|| name_above(&rows, &text));
    let menu = rows.iter().filter(|row| row.top > text.bottom() && row.height() < 0.75 * letters);
    let floor = menu.map(|row| row.top - 0.12 * letters).fold(LOWEST * height, f32::min);
    let area = room_for(&text, name.as_ref(), floor, width);
    let areas = Areas {
        text: Some(as_area(area, width, height)?),
        name: name.and_then(|name| as_area(plate(name), width, height)),
        ..Areas::default()
    };
    // A text of several lines at the usual place, with nothing else that could be one, is certain.
    let clear = best / (best + second);
    let confidence = (0.5 * clear + 0.9 * best.min(0.5)).min(1.0);
    Some(Proposal { areas, confidence, is_page: false })
}

fn as_area(row: Row, width: f32, height: f32) -> Option<Area> {
    Area::new(row.left / width, row.top / height, row.width() / width, row.height() / height).ok()
}

/// A proposal that is better than the areas that are used now.
fn better(regions: &[Region], width: f32, height: f32, now: &Areas) -> Option<Proposal> {
    /// Below this, from 0 to 1, a proposal is no reason to give up anything.
    const CERTAIN: f32 = 0.6;

    let new = propose(regions, width, height)?;
    let (Some(text), Some(proposed)) = (now.text, new.areas.text) else { return Some(new) };
    let (text, proposed) = (as_row(text, width, height), as_row(proposed, width, height));
    let rows = rows(regions);
    let is_name = |row: &Row| new.areas.name.is_some_and(|name| holds(&as_row(name, width, height), row));
    let letters = |row: &&Row| holds(&proposed, row) && !is_name(row) && row.centre() < FOOT * height;
    let story = || rows.iter().filter(letters);
    // Smaller rows are buttons. The reader knows how to leave them out, so they do little harm.
    let largest = story().map(Row::height).fold(0.0, f32::max);
    let has_text = story().filter(|row| row.height() > 0.7 * largest).all(|row| holds(&text, row));
    let name_fits = match (now.name, new.areas.name) {
        (Some(now), Some(new)) => {
            let new = as_row(new, width, height);
            rows.iter().filter(|row| holds(&new, row)).all(|row| holds(&as_row(now, width, height), row))
        }
        // Nobody speaks on this picture.
        (_, None) => true,
        (None, Some(_)) => false,
    };
    if new.confidence < CERTAIN {
        return None;
    }
    if now.name.is_none() && text.height() > 0.5 * height && !new.is_page {
        // After a page the box comes back, in the lower part of the screen. Anything else may be the
        // beginning of the next page.
        return (new.areas.name.is_some() || proposed.top > 0.7 * height).then_some(new);
    }
    if has_text && name_fits {
        return None;
    }
    if has_text && !new.is_page {
        // Only the name plate was missing or wrong.
        return Some(Proposal { areas: Areas { text: now.text, ..new.areas }, ..new });
    }
    Some(new)
}

fn as_row(area: Area, width: f32, height: f32) -> Row {
    Row {
        left: area.left() * width,
        top: area.top() * height,
        right: (area.left() + area.width()) * width,
        bottom: (area.top() + area.height()) * height,
    }
}

/// Whether an area holds a line of text, but for the air around the letters.
fn holds(area: &Row, line: &Row) -> bool {
    let air = 0.3 * line.height();
    area.left <= line.left + air
        && area.right + air >= line.right
        && area.top <= line.top + air
        && area.bottom + air >= line.bottom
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
    if stack.rows.len() == 1 && middle > FOOT * height {
        return 0.0;
    }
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

    /// The box of a common engine: a name, two lines, and a row of buttons at the foot of the screen.
    fn usual_box(line: f32) -> Vec<Region> {
        let buttons = [420.0, 480.0, 600.0, 660.0].map(|left| region(left, 700.0, 50.0, 16.0));
        let text = [
            region(240.0, 541.0, 90.0, 36.0),
            region(265.0, 584.0, line, 28.0),
            region(265.0, 611.0, 300.0, 28.0),
        ];
        [&text[..], &buttons[..]].concat()
    }

    #[test]
    fn a_box_that_works_stays() {
        let first = propose(&usual_box(700.0), 1280.0, 720.0).unwrap();
        for line in [320.0, 450.0, 720.0] {
            assert_eq!(better(&usual_box(line), 1280.0, 720.0, &first.areas), None, "{line}");
        }
        // Somebody speaks on this picture, and nobody has seen the plate yet.
        let nameless = Areas { name: None, ..first.areas };
        let better = better(&usual_box(700.0), 1280.0, 720.0, &nameless).unwrap();
        assert_eq!((better.areas.text, better.areas.name.is_some()), (first.areas.text, true));
    }

    #[test]
    fn a_box_that_cuts_the_text_off_is_given_up() {
        let small = Areas { text: Area::new(0.2, 0.8, 0.3, 0.1).ok(), ..Areas::default() };
        assert!(better(&usual_box(700.0), 1280.0, 720.0, &small).is_some());
    }

    #[test]
    fn a_page_full_of_text_is_a_page_and_has_no_name() {
        let mut page: Vec<_> = (0..7).map(|at| region(300.0, 60.0 + 70.0 * at as f32, 640.0, 28.0)).collect();
        page.push(region(130.0, 200.0, 90.0, 28.0));
        let found = propose(&page, 1280.0, 720.0).unwrap();
        assert!(found.is_page);
        let area = found.areas.text.unwrap();
        assert!(found.areas.name.is_none() && area.left() < 0.1 && area.top() < 0.08);
        assert!(area.top() + area.height() > 0.95, "there is room for more");
        let back = better(&usual_box(700.0), 1280.0, 720.0, &found.areas).unwrap();
        assert!(!back.is_page && back.areas.text.unwrap().height() < 0.3, "the box has come back");
        assert_eq!(better(&page, 1280.0, 720.0, &found.areas), None);
    }

    #[test]
    fn nothing_is_proposed_while_a_menu_is_shown() {
        let mut title: Vec<_> = [50.0, 45.0, 110.0, 60.0, 42.0]
            .iter()
            .enumerate()
            .map(|(at, &width)| region(70.0, 270.0 + 34.0 * at as f32, width, 26.0))
            .collect();
        title.push(region(310.0, 640.0, 300.0, 60.0));
        assert_eq!(propose(&title, 1280.0, 720.0), None);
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
