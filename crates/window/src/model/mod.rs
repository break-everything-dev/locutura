//! What the window shows and what it says, as plain functions of what the reader has told us.
//!
//! Nothing in here knows Qt. Each page has a file with a `view`, a structure that serialises to exactly
//! what the page asks for, and the functions that turn something a person does into the request that it
//! means. The wording of the window is here and nowhere else, except for titles of buttons.

pub mod cast;
pub mod colours;
pub mod diff;
pub mod engines;
pub mod first_run;
pub mod known;
pub mod marking;
pub mod now;
pub mod play;
pub mod research;
pub mod settings;
pub mod shell;
pub mod shortcuts;
pub mod voices;
pub mod words;
