//! Two frames on a picture of the game: around the text, and around the name of whoever speaks.
//!
//! Everything is in fractions of the picture, so that no resolution matters.

use locutura_core::{Area, Areas};
use serde::Serialize;

/// Which frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Which {
    /// The text box.
    #[default]
    Text,
    /// The name plate.
    Name,
}

/// Which edges move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    /// -1 for the left edge, 1 for the right one, 0 for neither.
    pub across: i8,
    /// -1 for the upper edge, 1 for the lower one, 0 for neither.
    pub down: i8,
}

/// The frames, and which of them the keyboard and the mouse work on.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frames {
    /// Around the text.
    pub text: Option<Area>,
    /// Around the name, if the game shows one.
    pub name: Option<Area>,
    /// The one that is being worked on.
    pub active: Which,
}

/// A frame for the page: all zero if there is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Frame {
    /// Whether there is one.
    pub here: bool,
    /// Its left edge.
    pub x: f32,
    /// Its upper edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

/// The smallest frame: anything less cannot be seen, let alone gripped.
const LEAST: (f32, f32) = (0.02, 0.02);

impl Which {
    /// The frame with that name on the page.
    pub fn named(name: &str) -> Self {
        if name == "name" { Self::Name } else { Self::Text }
    }
}

impl Frames {
    /// The frames of a game, ready to be corrected.
    pub const fn of(areas: Areas) -> Self {
        Self { text: areas.text, name: areas.name, active: Which::Text }
    }

    /// What the reader needs. Whatever a person sends from here, they have looked at.
    pub const fn areas(self) -> Areas {
        Areas { text: self.text, name: self.name, approved: true, proven: false }
    }

    /// One of the two.
    pub const fn get(self, which: Which) -> Option<Area> {
        match which {
            Which::Text => self.text,
            Which::Name => self.name,
        }
    }

    /// One of the two for the page.
    pub fn frame(self, which: Which) -> Frame {
        self.get(which).map_or_else(Frame::default, |area| Frame {
            here: true,
            x: area.left(),
            y: area.top(),
            width: area.width(),
            height: area.height(),
        })
    }

    const fn set(&mut self, which: Which, area: Option<Area>) {
        match which {
            Which::Text => self.text = area,
            Which::Name => self.name = area,
        }
    }

    /// Draws the active frame anew, from one corner to the opposite one, whichever way the mouse went.
    pub fn draw(&mut self, from: (f32, f32), to: (f32, f32)) {
        let (left, right) = ordered(from.0, to.0);
        let (top, bottom) = ordered(from.1, to.1);
        self.set(self.active, area(left, top, right, bottom));
    }

    /// A drawing is over. Somebody who has just framed the text will want to frame the name next.
    pub fn drawn(&mut self) {
        if self.active == Which::Text && self.text.is_some() && self.name.is_none() {
            self.active = Which::Name;
        }
    }

    /// Moves a frame without changing its size. It stops at the edge of the picture.
    pub fn shift(&mut self, which: Which, across: f32, down: f32) {
        let Some(old) = self.get(which) else { return };
        let left = (old.left() + across).clamp(0.0, 1.0 - old.width());
        let top = (old.top() + down).clamp(0.0, 1.0 - old.height());
        self.set(which, area(left, top, left + old.width(), top + old.height()));
    }

    /// Moves edges of a frame. They never pass each other.
    pub fn stretch(&mut self, which: Which, edges: Edges, across: f32, down: f32) {
        let Some(old) = self.get(which) else { return };
        let (mut left, mut right) = (old.left(), old.left() + old.width());
        let (mut top, mut bottom) = (old.top(), old.top() + old.height());
        match edges.across {
            -1 => left = (left + across).clamp(0.0, right - LEAST.0),
            1 => right = (right + across).clamp(left + LEAST.0, 1.0),
            _ => {}
        }
        match edges.down {
            -1 => top = (top + down).clamp(0.0, bottom - LEAST.1),
            1 => bottom = (bottom + down).clamp(top + LEAST.1, 1.0),
            _ => {}
        }
        self.set(which, area(left, top, right, bottom));
    }

    /// Takes the frame around the name away. Without the one around the text nothing could be read.
    pub const fn without_name(&mut self) {
        self.name = None;
        self.active = Which::Text;
    }

    /// Puts the active frame somewhere useful, for those who work with the keyboard and cannot draw.
    pub fn place(&mut self) {
        if self.get(self.active).is_some() {
            return;
        }
        let usual = match (self.active, self.text) {
            // Most games write at the bottom and put the name right above the text.
            (Which::Name, Some(text)) => {
                let height = (text.height() * 0.28).max(LEAST.1);
                let top = (text.top() - height).max(0.0);
                area(text.left(), top, text.left() + text.width() * 0.3, top + height)
            }
            _ => area(0.12, 0.72, 0.88, 0.95),
        };
        self.set(self.active, usual);
    }
}

fn ordered(one: f32, other: f32) -> (f32, f32) {
    let (one, other) = (one.clamp(0.0, 1.0), other.clamp(0.0, 1.0));
    (one.min(other), one.max(other))
}

fn area(left: f32, top: f32, right: f32, bottom: f32) -> Option<Area> {
    let large_enough = right - left >= LEAST.0 / 2.0 && bottom - top >= LEAST.1 / 2.0;
    large_enough.then(|| Area::new(left, top, right - left, bottom - top).ok()).flatten()
}

/// What the page says about what was read in the frames.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Preview {
    /// `none`, `reading`, `good` or `empty`.
    pub state: &'static str,
    /// The name.
    pub name: String,
    /// The text.
    pub text: String,
    /// What it means.
    pub words: &'static str,
}

impl Preview {
    /// While the reader is looking.
    pub fn looking() -> Self {
        Self { state: "reading", words: "Reading what is there…", ..Self::default() }
    }

    /// What the reader has seen.
    pub fn of(text: &str, name: Option<&str>, has_name: bool) -> Self {
        let text = text.trim();
        if text.is_empty() {
            return Self {
                state: "empty",
                words: "There is no text in this frame. Let the game show a line and take a new picture, or draw \
                        the frame somewhere else.",
                ..Self::default()
            };
        }
        let name = name.map(str::trim).unwrap_or_default();
        let words = if has_name && name.is_empty() {
            "Nothing is written in the frame for the name. That is fine if nobody in particular speaks here."
        } else {
            "If this is what the game says, you are done."
        };
        Self { state: "good", name: name.to_owned(), text: text.to_owned(), words }
    }
}

/// How sure the search is, as advice.
pub const fn found(areas: &Areas, confidence: f32) -> &'static str {
    if areas.text.is_none() {
        "No text box was found. Let the game type a line and look again, or draw the frame yourself."
    } else if confidence < 0.6 {
        "This might be it. Please look closely, and pull the frame into place if it is not."
    } else {
        "This looks like it. Pull the edges if anything is cut off."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames() -> Frames {
        Frames { text: Area::new(0.1, 0.7, 0.8, 0.2).ok(), ..Frames::default() }
    }

    fn near(frame: Frame, [x, y, width, height]: [f32; 4]) -> bool {
        [(frame.x, x), (frame.y, y), (frame.width, width), (frame.height, height)]
            .iter()
            .all(|(one, other)| (one - other).abs() < 1e-5)
    }

    #[test]
    fn a_frame_can_be_drawn_in_any_direction() {
        let mut frames = Frames::default();
        frames.draw((0.9, 0.95), (0.1, 0.7));
        assert!(near(frames.frame(Which::Text), [0.1, 0.7, 0.8, 0.25]));
    }

    #[test]
    fn after_the_text_comes_the_name() {
        let mut frames = Frames::default();
        frames.draw((0.1, 0.7), (0.9, 0.9));
        frames.drawn();
        assert_eq!(frames.active, Which::Name);
        frames.draw((0.1, 0.6), (0.3, 0.7));
        frames.drawn();
        assert_eq!(frames.active, Which::Name);
        assert!(frames.areas().approved);
    }

    #[test]
    fn a_click_without_a_movement_draws_nothing() {
        let mut frames = Frames::default();
        frames.draw((0.5, 0.5), (0.5, 0.5));
        assert_eq!(frames.text, None);
    }

    #[test]
    fn a_frame_stays_on_the_picture_when_it_is_moved() {
        let mut frames = frames();
        frames.shift(Which::Text, 0.5, 0.5);
        assert!(near(frames.frame(Which::Text), [0.2, 0.8, 0.8, 0.2]));
        frames.shift(Which::Text, -9.0, -9.0);
        assert!(near(frames.frame(Which::Text), [0.0, 0.0, 0.8, 0.2]));
    }

    #[test]
    fn edges_never_pass_each_other() {
        let mut frames = frames();
        frames.stretch(Which::Text, Edges { across: 1, down: 0 }, -5.0, 0.0);
        assert!(near(frames.frame(Which::Text), [0.1, 0.7, 0.02, 0.2]));
        frames.stretch(Which::Text, Edges { across: -1, down: -1 }, -5.0, -5.0);
        assert!(near(frames.frame(Which::Text), [0.0, 0.0, 0.12, 0.9]));
    }

    #[test]
    fn with_the_keyboard_the_name_starts_right_above_the_text() {
        let mut frames = frames();
        frames.active = Which::Name;
        frames.place();
        let (name, text) = (frames.frame(Which::Name), frames.frame(Which::Text));
        assert!((name.y + name.height - text.y).abs() < 1e-5 && name.width < text.width);
        frames.without_name();
        assert_eq!((frames.name, frames.active), (None, Which::Text));
    }

    #[test]
    fn the_preview_tells_people_whether_they_are_done() {
        assert_eq!(Preview::of("  ", None, false).state, "empty");
        assert!(Preview::of("You came back.", Some("Mirelle"), true).words.contains("you are done"));
        assert!(Preview::of("Rain.", None, true).words.contains("Nothing is written"));
    }
}
