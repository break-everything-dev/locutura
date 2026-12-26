//! Screens that are filled with text: menus, and pages like those of a book.

use super::Row;
use crate::networks::Region;

/// Separates a row of buttons at the foot of a box from the text above it. `height` is that of the box.
///
/// The detector takes a line of text for one long piece, or two, but labels for several. In some fonts words
/// stand far apart as well, so such a row must not go on with a text: that begins at the top.
pub(crate) fn without_buttons(regions: Vec<Region>, height: f32) -> (Vec<Region>, Option<Row>) {
    const PIECES: usize = 4;
    /// Where the row stands, as a part of the height.
    const FOOT: f32 = 0.75;
    /// The longest piece, as a part of the row: some labels run together.
    const LONGEST: f32 = 0.6;

    let rows: Vec<Row> = regions.iter().map(Row::from).collect();
    let foot = || rows.iter().filter(|row| row.centre() > FOOT * height);
    let tallest = foot().map(Row::height).fold(0.0, f32::max);
    // Specks between the labels do not count.
    let labels = || foot().filter(|row| row.height() > 0.6 * tallest && row.width() > row.height());
    let edge = |place: fn(&Row) -> f32, choose: fn(f32, f32) -> f32, from: f32| {
        labels().map(place).fold(from, choose)
    };
    let row = Row {
        left: edge(|row| row.left, f32::min, f32::MAX),
        top: edge(|row| row.top, f32::min, f32::MAX),
        right: edge(|row| row.right, f32::max, 0.0),
        bottom: edge(|row| row.bottom, f32::max, 0.0),
    };
    let is_line = labels().all(|label| (label.centre() - row.centre()).abs() < 0.5 * tallest);
    let is_long = labels().any(|label| label.width() > LONGEST * row.width());
    if labels().count() < PIECES || !is_line || is_long {
        return (regions, None);
    }
    let goes_on = rows.iter().any(|above| {
        above.width() > above.height()
            && above.centre() < row.top
            && row.centre() - above.centre() < 2.2 * tallest
            && (0.8..1.25).contains(&(above.height() / tallest))
    });
    if goes_on {
        return (regions, None);
    }
    let kept = regions.into_iter().filter(|region| region.y < row.top || region.y > row.bottom);
    (kept.collect(), Some(row))
}

/// Whether the text is the title of a game: one line in letters much larger than those of the line below it.
/// The name of whoever speaks is hardly larger than the text, and never so much.
pub(crate) fn is_title(regions: &[Region]) -> bool {
    const LARGER: f32 = 1.6;
    /// A title may have two lines, and one below it. In heights of their letters.
    const LONG: f32 = 3.0;

    let rows: Vec<Row> = regions.iter().filter(|region| region.is_level()).map(Row::from).collect();
    let lines: Vec<&Row> = rows.iter().filter(|row| row.width() > LONG * row.height()).collect();
    let Some(title) = lines.iter().max_by(|one, other| one.height().total_cmp(&other.height())) else {
        return false;
    };
    let others: Vec<_> = lines.iter().filter(|row| *row != title).collect();
    (1..=2).contains(&others.len())
        && others.iter().all(|row| title.height() > LARGER * row.height() && row.centre() > title.centre())
}

/// Whether there is a list of buttons: many short labels of one size below each other, all of them the same
/// distance apart. Options are fewer, and lines of text are longer.
pub(crate) fn has_menu(rows: &[Row], height: f32) -> bool {
    const LABELS: usize = 5;
    /// In heights of the label.
    const LONGEST: f32 = 9.0;
    /// So much the distances may differ, as a part of them.
    const TREMBLING: f32 = 0.12;

    let is_label = |row: &&Row| row.width() < LONGEST * row.height() && row.height() < 0.09 * height;
    let labels: Vec<Row> = rows.iter().filter(is_label).copied().collect();
    labels.iter().any(|first| {
        let same = |row: &&Row| {
            let near = |one: f32, other: f32| (one - other).abs() < 0.6 * first.height();
            (near(row.left, first.left) || near(row.middle(), first.middle()))
                && (0.65..1.5).contains(&(row.height() / first.height()))
        };
        let mut places: Vec<f32> = labels.iter().filter(same).map(Row::centre).collect();
        places.sort_by(f32::total_cmp);
        let distances: Vec<f32> = places.windows(2).map(|two| two[1] - two[0]).collect();
        // The longest run of equal distances.
        let (mut run, mut longest) = (1, 1);
        for two in distances.windows(2) {
            run = if (two[0] - two[1]).abs() < TREMBLING * two[0] { run + 1 } else { 1 };
            longest = longest.max(run);
        }
        longest + 1 >= LABELS
    })
}

/// The place of a text that fills the screen like a page of a book. Its paragraphs may stand apart, and the
/// names of whoever speaks may stand beside them.
pub(crate) fn page_of_text(rows: &[Row], width: f32, height: f32) -> Option<Row> {
    /// So many lines, and so much of the height of the screen. It begins at the top.
    const LINES: usize = 3;
    const TALL: f32 = 0.33;
    const TOP: f32 = 0.2;
    /// More than labels have, in heights of a line.
    const LINE: f32 = 9.0;
    /// Nothing on a page is farther away from the next line. A box is, from a caption or an option.
    const APART: f32 = 6.5;

    let usual = usual_height(rows)?;
    let lines = || rows.iter().filter(|row| (0.72..1.45).contains(&(row.height() / usual)));
    let extreme = |place: fn(&Row) -> f32, choose: fn(f32, f32) -> f32, from: f32| {
        lines().map(place).fold(from, choose)
    };
    let (top, bottom) =
        (extreme(|row| row.top, f32::min, f32::MAX), extreme(|row| row.bottom, f32::max, 0.0));
    let mut centres: Vec<f32> = lines().map(Row::centre).collect();
    centres.sort_by(f32::total_cmp);
    let apart = centres.windows(2).map(|two| two[1] - two[0]).fold(0.0, f32::max);
    let long = || lines().filter(|row| row.width() > LINE * usual);
    if centres.len() < LINES
        || long().count() * 2 < centres.len()
        || bottom - top < TALL * height
        || top > TOP * height
        || apart > APART * usual
        || are_centred(long(), usual)
    {
        return None;
    }
    // The page grows down to the buttons.
    let buttons = rows.iter().filter(|row| row.top > bottom && row.height() < 0.8 * usual);
    let floor = buttons.map(|row| row.top - 0.1 * usual).fold(height, f32::min);
    let left = (extreme(|row| row.left, f32::min, f32::MAX) - usual).max(0.0);
    let right = (width - left).max(extreme(|row| row.right, f32::max, 0.0) + usual).min(width);
    Some(Row { left, top: (top - 0.8 * usual).max(0.0), right, bottom: floor })
}

/// The height of most of the text, by its length: a row of small buttons has many parts.
fn usual_height(rows: &[Row]) -> Option<f32> {
    let mut sizes: Vec<(f32, f32)> = rows.iter().map(|row| (row.height(), row.width())).collect();
    sizes.sort_by(|one, other| one.0.total_cmp(&other.0));
    let half = sizes.iter().map(|size| size.1).sum::<f32>() / 2.0;
    let mut length = 0.0;
    let usual = sizes.iter().find(|size| {
        length += size.1;
        length >= half
    });
    usual.map(|size| size.0)
}

/// Whether lines of different lengths have the same middle, as options have.
fn are_centred<'a>(lines: impl Iterator<Item = &'a Row>, height: f32) -> bool {
    let (mut middles, mut lefts) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
    for line in lines {
        middles = (middles.0.min(line.middle()), middles.1.max(line.middle()));
        lefts = (lefts.0.min(line.left), lefts.1.max(line.left));
    }
    middles.1 - middles.0 < height && lefts.1 - lefts.0 > height
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 1280.0;
    const HEIGHT: f32 = 720.0;

    fn row(left: f32, top: f32, width: f32) -> Row {
        Row { left, top, right: left + width, bottom: top + 27.0 }
    }

    #[test]
    fn a_row_of_buttons_is_no_text() {
        let region = |left: f32, top: f32, width: f32| Region {
            x: left + width / 2.0,
            y: top + 9.0,
            width,
            height: 18.0,
            lean: 0.0,
        };
        let labels = [(162.0, 52.0), (218.0, 52.0), (340.0, 38.0), (394.0, 40.0), (512.0, 63.0)];
        let row = |top: f32| labels.map(|(left, width)| region(left, top, width)).to_vec();
        let text = [region(20.0, 10.0, 500.0), region(20.0, 38.0, 90.0), region(118.0, 38.0, 200.0)];
        let (kept, buttons) = without_buttons([&text[..], &row(122.0)].concat(), 141.0);
        assert_eq!((kept, buttons.is_some()), (text.to_vec(), true));
        // Words with wide gaps, as the first line of a text and as the last one.
        assert_eq!(without_buttons(row(20.0), 141.0).1, None);
        let lines = [row(80.0), row(104.0), row(128.0)].concat();
        assert_eq!(without_buttons(lines, 141.0).1, None);
    }

    #[test]
    fn a_large_line_above_a_small_one_is_a_title() {
        let region = |top: f32, width: f32, height: f32| Region {
            x: 60.0 + width / 2.0,
            y: top + height / 2.0,
            width,
            height,
            lean: 0.0,
        };
        assert!(is_title(&[region(20.0, 260.0, 56.0), region(84.0, 180.0, 26.0)]));
        let name = [region(4.0, 120.0, 36.0), region(44.0, 500.0, 28.0), region(71.0, 300.0, 28.0)];
        assert!(!is_title(&name));
        assert!(!is_title(&name[1..]) && !is_title(&name[..1]));
    }

    #[test]
    fn paragraphs_that_are_spread_over_the_screen_are_a_page() {
        let mut page = vec![row(448.0, 17.0, 434.0), row(320.0, 124.0, 642.0)];
        assert_eq!(page_of_text(&page, WIDTH, HEIGHT), None, "it might be anything");
        page.push(row(317.0, 241.0, 388.0));
        // Small buttons at the foot of the screen.
        page.extend((0..7).map(|at| Row { bottom: 718.0, ..row(400.0 + 60.0 * at as f32, 702.0, 45.0) }));
        let area = page_of_text(&page, WIDTH, HEIGHT).unwrap();
        assert!(area.top < 5.0 && area.bottom > 680.0 && area.bottom < 702.0, "{area:?}");
    }

    #[test]
    fn options_above_a_box_are_no_page() {
        let mut screen: Vec<_> = [300.0, 420.0, 360.0, 500.0, 330.0, 440.0]
            .iter()
            .enumerate()
            .map(|(at, &width)| row(640.0 - width / 2.0, 150.0 + 58.0 * at as f32, width))
            .collect();
        assert_eq!(page_of_text(&screen, WIDTH, HEIGHT), None);
        screen.truncate(3);
        screen.extend([row(265.0, 584.0, 700.0), row(265.0, 611.0, 500.0)]);
        assert_eq!(page_of_text(&screen, WIDTH, HEIGHT), None);
        assert!(!has_menu(&screen, HEIGHT));
    }

    #[test]
    fn a_list_of_buttons_is_a_menu() {
        let buttons: Vec<_> = [84.0, 58.0, 56.0, 144.0, 130.0, 70.0]
            .iter()
            .enumerate()
            .map(|(at, &width)| row(44.0, 206.0 + 40.0 * at as f32, width))
            .collect();
        assert!(has_menu(&buttons, HEIGHT));
        assert!(!has_menu(&buttons[..3], HEIGHT), "options may be as short as that");
    }
}
