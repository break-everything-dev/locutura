//! A reader that only pretends, for tests, for pictures of the window, and for working on it without a game.
//!
//! It has an invented game with an invented cast, remembers what it is told, and answers everything that the
//! protocol knows. It never says a word aloud.

mod game;
mod stage;
mod state;

pub use crate::bridge::testing::run_qml_tests;
pub use game::{Scene, line};
pub use stage::Stage;
