use std::time::Duration;

use locutura_core::{Area, Picture, PixelArea};
use serde::{Serialize, Serializer};
use tiny_skia::{FilterQuality, Path, PixmapMut, PixmapPaint, PixmapRef, Transform};

use crate::{
    Beat, BoxLook, Place, Story, Style, Typeface, figures,
    paint::{Canvas, HEIGHT, colour, polygon, rounded, scatter},
    typesetting::{Font, SetLine},
};

/// How often a moving backdrop moves.
const STEPS_PER_SECOND: f64 = 30.0;
/// How long the mark after a complete line is there, and then not there.
const BLINK: Duration = Duration::from_millis(500);

/// Draws the made-up game.
///
/// What it draws depends on nothing but the story, the style, the size and the moment. It keeps what
/// does not change between two pictures, so that drawing is quick.
pub struct Stage {
    story: Story,
    style: Style,
    width: u32,
    height: u32,
    plate_font: Font,
    text_font: Font,
    /// Everything that stays as it is while a line is being typed.
    still: Picture,
    painted: Option<Painted>,
    /// The lines of the beat that was drawn last.
    lines: Option<(usize, Vec<SetLine>)>,
    /// The picture before it is stretched.
    small: Picture,
}

/// What can be read on a picture, known because we have written it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Truth {
    /// The number of the beat in the story.
    pub beat: usize,
    /// Who really speaks, whatever the name plate says.
    pub speaker: Option<String>,
    /// The name plate.
    pub plate: Option<Written>,
    /// The text so far: all letters that are completely there.
    pub text: String,
    /// The text that it will become.
    pub full: String,
    /// Whether it is all there.
    pub complete: bool,
    /// The text so far, as it stands in the box, from top to bottom.
    pub lines: Vec<Written>,
    /// The whole box, with its edges.
    #[serde(serialize_with = "edges")]
    pub text_box: PixelArea,
    /// The sound across the picture.
    pub sound: Option<Written>,
    /// What there is to choose from at this moment.
    pub choices: Vec<Written>,
}

/// Words, and where on the picture they stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    /// The words.
    pub text: String,
    /// From the first letter to the last, and from the tallest letter to the deepest there could be.
    #[serde(serialize_with = "edges")]
    pub area: PixelArea,
}

/// A place in a picture as people write it: left, top, width, height.
fn edges<S: Serializer>(area: &PixelArea, serializer: S) -> Result<S::Ok, S::Error> {
    [area.left, area.top, area.width, area.height].serialize(serializer)
}

/// What the picture of everything that stays is a picture of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Painted {
    /// Only the backdrop; things move in front of it.
    Backdrop(Place),
    /// Everything but the text.
    Everything { beat: usize },
}

/// The text box in units, which are explained at [`HEIGHT`].
#[derive(Clone, Copy)]
struct BoxPlace {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl BoxPlace {
    const PADDING: f32 = 40.0;

    fn on(canvas_width: f32) -> Self {
        let margin = (canvas_width * 0.07).max(24.0);
        Self { left: margin, top: 506.0, width: canvas_width - 2.0 * margin, height: 188.0 }
    }
}

impl Stage {
    /// A stage for a story. The size is that of the pictures, in pixels.
    pub fn new(story: Story, style: Style, width: u32, height: u32) -> Self {
        Self {
            story,
            style,
            width: width.max(1),
            height: height.max(1),
            plate_font: Font::new(Typeface::Round),
            text_font: Font::new(style.typeface),
            still: Picture::default(),
            painted: None,
            lines: None,
            small: Picture::default(),
        }
    }

    /// The story that is played.
    pub fn story(&self) -> &Story {
        &self.story
    }

    /// How the game looks.
    pub fn style(&self) -> Style {
        self.style
    }

    /// Changes the size of the pictures.
    pub fn resize(&mut self, width: u32, height: u32) {
        let size = (width.max(1), height.max(1));
        if size != (self.width, self.height) {
            (self.width, self.height) = size;
            (self.painted, self.lines) = (None, None);
        }
    }

    /// How long it takes until the text of that beat is all there.
    ///
    /// # Panics
    /// If the story has no such beat.
    pub fn typing_time(&self, beat: usize) -> Duration {
        let letters = self.story.beats[beat].text.chars().count();
        self.letter_begins(letters.saturating_sub(1)) + self.style.letter_fade
    }

    /// When the picture will be another one, seen from `since` after the beginning of the beat. Nothing
    /// if it stays as it is.
    ///
    /// # Panics
    /// If the story has no such beat.
    pub fn next_change(&self, beat: usize, since: Duration) -> Option<Duration> {
        let after = |steps: f64, per_second: f64| {
            Duration::from_secs_f64((steps.floor() + 1.0) / per_second) + Duration::from_micros(1)
        };
        let moving =
            self.style.moving.then(|| after(since.as_secs_f64() * STEPS_PER_SECOND, STEPS_PER_SECOND));
        let typed = self.typing_time(beat);
        let text = if since < typed {
            let next = after(since.as_secs_f64() * self.speed(), self.speed());
            let fading = !self.style.letter_fade.is_zero();
            Some(if fading { next.min(since + Duration::from_millis(16)) } else { next }.min(typed))
        } else if self.has_marker(beat) {
            let blinks = since.saturating_sub(typed).as_millis() / BLINK.as_millis() + 1;
            Some(typed + BLINK * blinks as u32)
        } else {
            None
        };
        moving.into_iter().chain(text).min()
    }

    /// Draws a beat as it looks some time after it has begun, and says what can be read then.
    ///
    /// # Panics
    /// If the story has no such beat.
    pub fn draw(&mut self, beat: usize, since: Duration, into: &mut Picture) -> Truth {
        if self.style.stretched <= 1.0 {
            into.reset(self.width, self.height);
            return self.draw_unstretched(beat, since, into);
        }
        let shrunk = |length: u32| ((length as f32 / self.style.stretched) as u32).max(1);
        let mut small = std::mem::take(&mut self.small);
        small.reset(shrunk(self.width), shrunk(self.height));
        let mut truth = self.draw_unstretched(beat, since, &mut small);
        into.reset(self.width, self.height);
        stretch(&small, into);
        truth.stretch((small.width(), small.height()), (self.width, self.height));
        self.small = small;
        truth
    }

    fn draw_unstretched(&mut self, number: usize, since: Duration, into: &mut Picture) -> Truth {
        let beat = self.story.beats[number].clone();
        self.paint_still(number, &beat, (into.width(), into.height()));
        let size = (into.width(), into.height());
        into.reset(size.0, size.1).copy_from_slice(self.still.bytes());

        let mut truth = Truth {
            beat: number,
            speaker: beat.speaker.clone(),
            plate: None,
            text: String::new(),
            full: beat.text.clone(),
            complete: since >= self.typing_time(number),
            lines: Vec::new(),
            text_box: PixelArea { left: 0, top: 0, width: 1, height: 1 },
            sound: None,
            choices: Vec::new(),
        };
        let Some(mut canvas) = Canvas::over(into) else { return truth };
        if self.style.moving {
            let step = (since.as_secs_f64() * STEPS_PER_SECOND).floor() / STEPS_PER_SECOND;
            beat.place.paint_moving(&mut canvas, step as f32);
            self.paint_front(&mut canvas, &beat);
        }

        let on = Measure { canvas_width: canvas.width(), width: size.0, height: size.1 };
        let place = BoxPlace::on(canvas.width());
        truth.text_box = on.pixels(place.left, place.top, place.width, place.height);
        truth.plate = beat.plate.as_ref().map(|name| {
            let line = self.plate_font.set(name, PLATE_LETTERS, f32::MAX).remove(0);
            on.written(&line, place.left + 54.0, place.top + 3.0, PLATE_LETTERS, &self.plate_font)
        });
        truth.sound = beat.sound.as_ref().map(|word| {
            let line = self.plate_font.set(word, SOUND_LETTERS, f32::MAX).remove(0);
            on.written(&line, canvas.width() * 0.07, SOUND_BASELINE, SOUND_LETTERS, &self.plate_font)
        });
        self.write_text(&mut canvas, on, number, since, &mut truth);
        if truth.complete {
            truth.choices = self.offer_choices(&mut canvas, on, &beat.choices);
            let blinking = since.saturating_sub(self.typing_time(number));
            if self.has_marker(number) && (blinking.as_millis() / BLINK.as_millis()).is_multiple_of(2) {
                let (x, y) = (place.left + place.width - 44.0, place.top + place.height - 34.0);
                let mark = polygon(&[(x - 10.0, y), (x + 10.0, y), (x, y + 12.0)]);
                canvas.fill(mark.as_ref(), colour(self.inks().1, 0.95));
            }
        }
        truth
    }

    /// Paints what stays, unless it has been painted already.
    fn paint_still(&mut self, number: usize, beat: &Beat, (width, height): (u32, u32)) {
        let wanted = if self.style.moving {
            Painted::Backdrop(beat.place)
        } else {
            Painted::Everything { beat: number }
        };
        if self.painted == Some(wanted) {
            return;
        }
        self.painted = Some(wanted);
        let mut still = std::mem::take(&mut self.still);
        still.reset(width, height);
        if let Some(mut canvas) = Canvas::over(&mut still) {
            beat.place.paint_still(&mut canvas);
            if !self.style.moving {
                beat.place.paint_moving(&mut canvas, 0.0);
                self.paint_front(&mut canvas, beat);
            }
        }
        self.still = still;
    }

    /// Paints whoever speaks, the sound, the box and the name plate.
    fn paint_front(&mut self, canvas: &mut Canvas<'_>, beat: &Beat) {
        let number =
            beat.speaker.as_ref().and_then(|who| self.story.cast.iter().position(|name| name == who));
        if let Some(number) = number.filter(|_| self.style.figures) {
            figures::paint(canvas, number, canvas.width() * 0.5, beat.plate != beat.speaker);
        }
        if let Some(word) = &beat.sound {
            paint_sound(canvas, &mut self.plate_font, word);
        }
        let place = BoxPlace::on(canvas.width());
        let around = |by: f32| {
            rounded(
                place.left - by,
                place.top - by,
                place.width + 2.0 * by,
                place.height + 2.0 * by,
                18.0 + by,
            )
        };
        for ring in 1..=5 {
            canvas.fill(around(ring as f32 * 2.0).as_ref(), colour(0x08_08_18, 0.045));
        }
        let (paper, ink) = self.inks();
        canvas.fill(around(0.0).as_ref(), colour(paper, self.style.opacity));
        canvas.stroke(around(-7.0).as_ref(), colour(ink, 0.32), 1.5);

        let Some(name) = &beat.plate else { return };
        let line = self.plate_font.set(name, PLATE_LETTERS, f32::MAX).remove(0);
        let shade =
            if beat.plate == beat.speaker { number.map_or(0x4C_50_70, figures::accent) } else { 0x4C_50_70 };
        let badge = rounded(place.left + 26.0, place.top - 28.0, line.width() + 56.0, 44.0, 22.0);
        canvas.fill(badge.as_ref(), colour(shade, 1.0));
        canvas.stroke(badge.as_ref(), colour(0xFF_FF_FF, 0.5), 1.5);
        let (left, base) = (place.left + 54.0, place.top + 3.0);
        for set in &line.letters {
            if let Some(shape) = self.plate_font.outline(set.letter) {
                canvas.stamp(shape, left + set.left, base, PLATE_LETTERS, colour(0xFF_FF_FF, 1.0));
            }
        }
    }

    /// Writes the letters that have appeared by now, and notes them in the truth.
    fn write_text(
        &mut self,
        canvas: &mut Canvas<'_>,
        on: Measure,
        beat: usize,
        since: Duration,
        truth: &mut Truth,
    ) {
        let size = 27.0 * self.style.text_size;
        let place = BoxPlace::on(canvas.width());
        if self.lines.as_ref().is_none_or(|(of, _)| *of != beat) {
            let lines = self.text_font.set(&truth.full, size, place.width - 2.0 * BoxPlace::PADDING);
            self.lines = Some((beat, lines));
        }
        let (_, ink) = self.inks();
        let Some((_, lines)) = &self.lines else { return };
        let mut whole = 0;
        for (row, line) in lines.iter().enumerate() {
            let base = place.top + 34.0 + size * (self.text_font.ascent() + row as f32 * 1.42);
            let left = place.left + BoxPlace::PADDING;
            let mut there = SetLine { letters: Vec::new() };
            for set in &line.letters {
                let visible = self.visible(set.index, since);
                if visible >= 1.0 {
                    there.letters.push(*set);
                    whole = set.index + 1;
                }
                if visible > 0.0
                    && let Some(shape) = self.text_font.outline(set.letter)
                {
                    canvas.stamp(shape, left + set.left, base, size, colour(ink, visible));
                }
            }
            if !there.letters.is_empty() {
                truth.lines.push(on.written(&there, left, base, size, &self.text_font));
            }
        }
        truth.text = truth.full.chars().take(whole).collect();
    }

    /// Shows the options in the middle of the picture.
    fn offer_choices(&mut self, canvas: &mut Canvas<'_>, on: Measure, choices: &[String]) -> Vec<Written> {
        let (width, size, high) = (canvas.width(), 25.0, 58.0);
        let across = (width * 0.5).max(420.0).min(width - 40.0);
        let first = 262.0 - choices.len() as f32 * (high + 18.0) / 2.0;
        let mut written = Vec::new();
        for (row, choice) in choices.iter().enumerate() {
            let top = first + row as f32 * (high + 18.0);
            let button = rounded((width - across) / 2.0, top, across, high, high / 2.0);
            let (paper, ink) = if row == 0 { (0xFF_E9_C4, 0x3A_2A_40) } else { (0x20_24_48, 0xF6_F2_FF) };
            canvas.fill(button.as_ref(), colour(paper, 0.93));
            canvas.stroke(button.as_ref(), colour(0xFF_FF_FF, 0.45), 1.5);
            let line = self.plate_font.set(choice, size, f32::MAX).remove(0);
            let (left, base) = ((width - line.width()) / 2.0, top + 37.0);
            for set in &line.letters {
                if let Some(shape) = self.plate_font.outline(set.letter) {
                    canvas.stamp(shape, left + set.left, base, size, colour(ink, 1.0));
                }
            }
            written.push(on.written(&line, left, base, size, &self.plate_font));
        }
        written
    }

    fn has_marker(&self, beat: usize) -> bool {
        self.style.marker && self.story.beats[beat].choices.is_empty()
    }

    /// The colours of the box and of what is written on it.
    fn inks(&self) -> (u32, u32) {
        match self.style.text_box {
            BoxLook::Night => (0x1A_1D_3D, 0xF7_F3_FF),
            BoxLook::Paper => (0xFB_F3_E4, 0x3A_2E_44),
        }
    }

    /// Letters in a second.
    fn speed(&self) -> f64 {
        f64::from(self.style.letters_per_second)
    }

    /// When a letter begins to appear.
    fn letter_begins(&self, index: usize) -> Duration {
        if self.speed() <= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64((index + 1) as f64 / self.speed())
        }
    }

    /// How much of a letter can be seen, from 0 to 1.
    fn visible(&self, index: usize, since: Duration) -> f32 {
        let Some(age) = since.checked_sub(self.letter_begins(index)) else { return 0.0 };
        if age >= self.style.letter_fade { 1.0 } else { age.div_duration_f32(self.style.letter_fade) }
    }
}

/// The size of the letters on a name plate.
const PLATE_LETTERS: f32 = 24.0;
/// The size of a sound that is written across the picture, and where its letters stand.
const SOUND_LETTERS: f32 = 128.0;
const SOUND_BASELINE: f32 = 236.0;

fn paint_sound(canvas: &mut Canvas<'_>, font: &mut Font, word: &str) {
    let left = canvas.width() * 0.07;
    let line = font.set(word, SOUND_LETTERS, f32::MAX).remove(0);
    for (rim, fill) in [(true, 0x2A_10_24), (false, 0xFF_D8_5E)] {
        for set in &line.letters {
            let base = SOUND_BASELINE + 9.0 - 18.0 * scatter(set.index as u32 + 3);
            if let Some(shape) =
                font.outline(set.letter).and_then(|shape| placed(shape, left + set.left, base))
            {
                if rim {
                    canvas.stroke(Some(&shape), colour(fill, 1.0), 20.0);
                } else {
                    canvas.fill(Some(&shape), colour(fill, 1.0));
                }
            }
        }
    }
}

fn placed(shape: &Path, x: f32, y: f32) -> Option<Path> {
    shape.clone().transform(Transform::from_translate(x, y).pre_scale(SOUND_LETTERS, SOUND_LETTERS))
}

impl SetLine {
    /// From the left edge of the first letter to the right one of the last.
    fn width(&self) -> f32 {
        self.letters.last().map_or(0.0, |last| last.right)
    }
}

/// Turns units into pixels.
#[derive(Clone, Copy)]
struct Measure {
    canvas_width: f32,
    width: u32,
    height: u32,
}

impl Measure {
    fn pixels(self, left: f32, top: f32, width: f32, height: f32) -> PixelArea {
        let area = Area::new(
            left / self.canvas_width,
            top / HEIGHT,
            width.max(1.0) / self.canvas_width,
            height / HEIGHT,
        );
        area.unwrap_or(Area::WHOLE).in_pixels(self.width, self.height)
    }

    fn written(self, line: &SetLine, left: f32, base: f32, size: f32, font: &Font) -> Written {
        let (ascent, descent) = (font.ascent() * size, font.descent() * size);
        Written {
            text: line.letters.iter().map(|set| set.letter).collect(),
            area: self.pixels(left, base - ascent, line.width(), ascent + descent),
        }
    }
}

impl Truth {
    /// Where everything is after the picture has been stretched.
    fn stretch(&mut self, from: (u32, u32), to: (u32, u32)) {
        let written =
            self.plate.iter_mut().chain(&mut self.lines).chain(&mut self.sound).chain(&mut self.choices);
        for area in written.map(|written| &mut written.area).chain([&mut self.text_box]) {
            if let Ok(part) = area.of(from.0, from.1) {
                *area = part.in_pixels(to.0, to.1);
            }
        }
    }
}

fn stretch(small: &Picture, into: &mut Picture) {
    let (width, height) = (into.width(), into.height());
    let across = width as f32 / small.width() as f32;
    let down = height as f32 / small.height() as f32;
    let smooth = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    let from = PixmapRef::from_bytes(small.bytes(), small.width(), small.height());
    let to = PixmapMut::from_bytes(into.reset(width, height), width, height);
    if let (Some(from), Some(mut to)) = (from, to) {
        to.draw_pixmap(0, 0, from, &smooth, Transform::from_scale(across, down), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn stage(style: Style) -> Stage {
        Stage::new(Story::sample(), style, 640, 360)
    }

    fn find(stage: &Stage, is: fn(&Beat) -> bool) -> usize {
        stage.story().beats.iter().position(is).unwrap()
    }

    #[test]
    fn the_same_moment_gives_the_same_picture() {
        let style = Style { moving: true, ..Style::default() };
        let (mut one, mut other) = (stage(style), stage(style));
        let (mut first, mut second) = (Picture::default(), Picture::default());
        one.draw(4, at(100), &mut first);
        one.draw(9, at(3000), &mut first);
        let truth = one.draw(1, at(700), &mut first);
        assert_eq!(other.draw(1, at(700), &mut second), truth);
        assert!(first == second, "what was drawn before makes no difference");
    }

    #[test]
    fn letters_appear_one_after_the_other() {
        let mut stage = stage(Style { letters_per_second: 10.0, ..Style::default() });
        let mut picture = Picture::default();
        assert_eq!(stage.draw(2, at(50), &mut picture).text, "");
        assert_eq!(stage.draw(2, at(650), &mut picture).text, "It was");
        let end = stage.draw(2, stage.typing_time(2), &mut picture);
        assert!(end.complete);
        assert_eq!(end.text, "It was the last one.");
        assert_eq!(
            end.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(),
            ["It was the last one."]
        );
    }

    #[test]
    fn a_fading_letter_counts_once_it_is_there() {
        let style = Style { letters_per_second: 10.0, letter_fade: at(200), ..Style::default() };
        let mut stage = stage(style);
        let mut picture = Picture::default();
        assert_eq!(stage.draw(2, at(250), &mut picture).text, "");
        assert_eq!(stage.draw(2, at(310), &mut picture).text, "I");
    }

    #[test]
    fn the_picture_changes_when_the_stage_says_so_and_not_before() {
        for style in [Style::default(), Style { moving: true, letter_fade: at(120), ..Style::default() }] {
            let mut stage = stage(style);
            let (mut before, mut after) = (Picture::default(), Picture::default());
            let mut now = Duration::ZERO;
            for _ in 0..60 {
                let next = stage.next_change(1, now).unwrap();
                assert!(next > now);
                stage.draw(1, now, &mut before);
                stage.draw(1, next.saturating_sub(Duration::from_micros(2)), &mut after);
                assert!(style.moving || before == after, "something has moved at {now:?} before it was due");
                now = next;
            }
        }
    }

    #[test]
    fn a_complete_line_without_a_marker_stays_as_it_is() {
        let stage = stage(Style { marker: false, ..Style::default() });
        assert_eq!(stage.next_change(1, at(60_000)), None);
    }

    #[test]
    fn options_come_after_the_question() {
        let mut stage = stage(Style::default());
        let question = find(&stage, |beat| !beat.choices.is_empty());
        let mut picture = Picture::default();
        assert_eq!(stage.draw(question, at(100), &mut picture).choices, []);
        let truth = stage.draw(question, at(60_000), &mut picture);
        assert_eq!(truth.choices.len(), 3);
        assert!(truth.choices.windows(2).all(|two| two[0].area.top < two[1].area.top));
    }

    #[test]
    fn the_truth_says_where_the_words_are() {
        let mut stage = stage(Style { opacity: 1.0, marker: false, ..Style::default() });
        let mut picture = Picture::default();
        let truth = stage.draw(0, at(60_000), &mut picture);
        assert!(truth.lines.len() > 1);
        let bright = |area: PixelArea| {
            picture.part(area).bytes().as_chunks::<4>().0.iter().filter(|pixel| pixel[1] > 200).count()
        };
        let written: usize = truth.lines.iter().map(|line| bright(line.area)).sum();
        assert!(written > 500);
        let inside = PixelArea {
            left: truth.text_box.left + 8,
            top: truth.text_box.top + 8,
            width: truth.text_box.width - 16,
            height: truth.text_box.height - 16,
        };
        assert_eq!(bright(inside), written, "nothing is written anywhere else in the box");
    }

    #[test]
    fn a_stretched_picture_has_its_words_in_the_same_place() {
        let (mut sharp, mut picture) = (stage(Style::default()), Picture::default());
        let mut blurred = stage(Style { stretched: 2.0, ..Style::default() });
        let wanted = sharp.draw(1, at(60_000), &mut picture);
        let truth = blurred.draw(1, at(60_000), &mut picture);
        assert_eq!((picture.width(), picture.height()), (640, 360));
        assert_eq!(truth.text, wanted.text);
        assert!(truth.text_box.left.abs_diff(wanted.text_box.left) <= 2);
        assert!(truth.lines[0].area.width.abs_diff(wanted.lines[0].area.width) <= 4);
    }

    #[test]
    fn every_line_of_the_story_fits_into_the_box() {
        for typeface in [Typeface::Round, Typeface::Book] {
            let mut stage = Stage::new(Story::sample(), Style { typeface, ..Style::default() }, 1280, 720);
            let mut picture = Picture::default();
            for beat in 0..stage.story().beats.len() {
                let truth = stage.draw(beat, at(60_000), &mut picture);
                let last = truth.lines.last().unwrap().area;
                assert!(
                    last.top + last.height < truth.text_box.top + truth.text_box.height,
                    "{}",
                    truth.full
                );
            }
        }
    }
}
