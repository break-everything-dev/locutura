//! A made-up visual novel: the ground on which everything else is tested.
//!
//! No real game may appear in this project, so here is one of our own. It is drawn from simple shapes,
//! it types its lines letter by letter as real ones do, and beside every picture it says what is
//! written on it. The same moment always gives the same picture, to the last bit.
//!
//! ```
//! use std::time::Duration;
//! use locutura_core::Picture;
//! use locutura_testkit::{Stage, Story, Style};
//!
//! let mut stage = Stage::new(Story::sample(), Style::default(), 1280, 720);
//! let mut picture = Picture::default();
//! // The second line of the story, half a second after it has appeared:
//! let truth = stage.draw(1, Duration::from_millis(500), &mut picture);
//! assert_eq!(truth.plate.as_ref().unwrap().text, "Wren");
//! assert!(truth.full.starts_with(&truth.text) && !truth.complete);
//! ```
//!
//! [`Playthrough`] adds a clock and somebody who presses "next". The program `mock-game` shows all of
//! it in a window, or writes the pictures to a folder.

mod figures;
mod paint;
mod places;
mod playthrough;
mod stage;
mod story;
mod style;
mod typesetting;

pub use places::Place;
pub use playthrough::Playthrough;
pub use stage::{Stage, Truth, Written};
pub use story::{Beat, Story, StoryError};
pub use style::{BoxLook, Style, Typeface};
