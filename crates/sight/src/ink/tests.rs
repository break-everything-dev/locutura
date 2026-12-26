use locutura_core::{Picture, PixelArea};

use super::*;
use crate::drawn::{Pen, Sheet};

const WHITE: Ink = Ink { colour: [255; 3], loose: 120, outline: None };

fn style(size: u32) -> Style {
    Style { em: size as f32, inks: vec![WHITE], blank: USUAL_BLANK, blankless: false }
}

/// The lines that are seen: top and bottom, and how many stretches they have.
fn seen(picture: &Picture, style: &Style) -> Vec<(u32, u32, usize)> {
    let mut finder = Finder::default();
    finder.find(picture, style, Typing::Goes);
    finder.bands().iter().map(|band| (band.top, band.bottom, finder.stretches(band).len())).collect()
}

fn words(picture: &Picture, style: &Style) -> Vec<Vec<(u32, u32)>> {
    let mut finder = Finder::default();
    finder.find(picture, style, Typing::Goes);
    let line = |band| finder.stretches(band).iter().map(|stretch| (stretch.left, stretch.right)).collect();
    finder.bands().iter().map(line).collect()
}

#[test]
fn every_line_is_a_band_and_every_word_a_stretch() {
    let mut sheet = Sheet::dark();
    let end = sheet.write(20, 10, "The dog sings", Pen::default());
    sheet.write(20, 55, "all night.", Pen::default());
    let lines = seen(&sheet.picture, &style(30));
    assert_eq!(
        lines.iter().map(|line| line.2).collect::<Vec<_>>(),
        [3, 2],
        "{:?}",
        words(&sheet.picture, &style(30))
    );
    assert!(lines[0].0.abs_diff(10) <= 1 && lines[0].1.abs_diff(40) <= 1, "{lines:?}");
    let words = words(&sheet.picture, &style(30));
    assert_eq!(words[0][0].0, 20);
    assert_eq!(words[0][2].1, end, "the front is where the last letter ends");
}

#[test]
fn large_letters_are_looked_at_with_large_steps_and_found_in_the_same_place() {
    let pen = Pen { size: 90, ..Pen::default() };
    let mut sheet = Sheet::new(2000, 300, [30, 20, 10]);
    let end = sheet.write(60, 40, "So quiet", pen);
    let words = words(&sheet.picture, &style(90));
    assert_eq!(words[0].len(), 2);
    assert!(words[0][0].0.abs_diff(60) <= 4 && words[0][1].1.abs_diff(end) <= 4, "{words:?}");
}

#[test]
fn lines_that_touch_are_cut_apart() {
    let mut sheet = Sheet::dark();
    sheet.write(20, 10, "going up again", Pen::default());
    sheet.write(20, 49, "the hill", Pen::default());
    sheet.write(20, 88, "it is late", Pen::default());
    // Tails that reach down to the next line.
    for top in [40, 79] {
        sheet.fill(PixelArea { left: 21, top, width: 3, height: 9 }, [255; 3]);
    }
    let lines = seen(&sheet.picture, &style(30));
    assert_eq!(lines.iter().map(|line| line.2).collect::<Vec<_>>(), [3, 2, 3], "{lines:?}");
}

#[test]
fn surfaces_and_long_lines_are_no_letters() {
    let mut sheet = Sheet::dark();
    sheet.write(40, 60, "In a frame", Pen::default());
    // The edge of the box, a button, and a line across.
    for (left, top, width, height) in [(5, 5, 3, 190), (890, 5, 3, 190), (5, 5, 888, 3), (5, 192, 888, 3)] {
        sheet.fill(PixelArea { left, top, width, height }, [255; 3]);
    }
    sheet.fill(PixelArea { left: 600, top: 120, width: 60, height: 40 }, [255; 3]);
    let lines = seen(&sheet.picture, &style(30));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].2, 3);
}

#[test]
fn a_thin_letter_between_two_columns_is_no_blank() {
    let mut sheet = Sheet::dark();
    // "ail", with the i only half as bright in two columns.
    let end = sheet.write(20, 10, "a", Pen::default());
    sheet.fill(PixelArea { left: end + 3, top: 18, width: 2, height: 15 }, [165, 145, 145]);
    sheet.write(end + 7, 10, "l", Pen::default());
    let style = Style { blank: 0.2, ..style(30) };
    assert_eq!(seen(&sheet.picture, &style)[0].2, 1);
}

#[test]
fn a_letter_that_fades_in_does_not_count_before_the_text_rests() {
    let mut sheet = Sheet::dark();
    let end = sheet.write(20, 10, "goo", Pen::default());
    sheet.write(end + 3, 10, "d", Pen { colour: [170, 150, 150], ..Pen::default() });
    let mut finder = Finder::default();
    let mut front = |typing| {
        finder.find(&sheet.picture, &style(30), typing);
        finder.stretches(&finder.bands()[0]).last().unwrap().right
    };
    assert_eq!(front(Typing::Goes), end);
    assert!(front(Typing::Rests) > end + 3);
}

#[test]
fn with_an_outline_the_picture_behind_the_letters_does_not_matter() {
    let mut sheet = Sheet::new(900, 120, [200, 180, 160]);
    // Strokes in the colour of the letters, but without an outline.
    for at in 0..14 {
        sheet.fill(PixelArea { left: 15 + at * 61, top: 5, width: 4, height: 100 - at }, [255; 3]);
    }
    sheet.write(60, 40, "snow falls", Pen { outline: Some([0; 3]), blank: 45, ..Pen::default() });
    let outlined =
        Style { inks: vec![Ink { outline: Some([0; 3]), loose: TOLERANCE, ..WHITE }], ..style(30) };
    let lines = seen(&sheet.picture, &outlined);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].2, 2, "{lines:?} {:?}", words(&sheet.picture, &outlined));
}

#[test]
fn words_in_another_colour_are_seen_with_a_second_ink() {
    let mut sheet = Sheet::dark();
    let end = sheet.write(20, 10, "Find", Pen::default());
    let end = sheet.write(end + 10, 10, "Ember", Pen { colour: [40, 160, 250], ..Pen::default() });
    sheet.write(end + 10, 10, "now", Pen::default());
    let mut style = style(30);
    assert_eq!(seen(&sheet.picture, &style)[0].2, 2);
    style.inks.push(Ink { colour: [40, 160, 250], ..WHITE });
    assert_eq!(seen(&sheet.picture, &style)[0].2, 3);
}

#[test]
fn an_empty_picture_has_no_lines() {
    assert_eq!(seen(&Picture::default(), &style(30)), []);
    assert_eq!(seen(&Sheet::dark().picture, &style(30)), []);
}

#[test]
fn signs_are_told_apart_by_their_shape() {
    use Shape::{Closes, Dash, Dot, Exclamation, Opens, Other, Question, Quotation};

    let look_at = |text: &str, size: u32| {
        let mut sheet = Sheet::dark();
        sheet.write(20, 10, text, Pen { size, ..Pen::default() });
        let mut finder = Finder::default();
        let em = size as f32;
        finder.find(&sheet.picture, &style(size), Typing::Rests);
        let marks = finder.marks(&sheet.picture, &style(size), 10.0, em);
        marks.iter().map(|mark| mark.shape).collect::<Vec<_>>()
    };
    for size in [18, 30, 44] {
        assert_eq!(look_at("(.!?)", size), [Opens, Dot, Exclamation, Question, Closes], "{size}");
        // The strokes of a quotation mark may touch.
        let mut quoted = look_at("\".\"—", size);
        quoted.dedup();
        assert_eq!(quoted, [Quotation, Dot, Quotation, Dash], "{size}");
        assert_eq!(look_at("i l 1 a t", size), [Other; 5], "{size}");
    }
}
