//! How lines of text stand to each other: which of them belong to one text, and which is a name.

mod in_box;
mod screens;
mod stack;

pub(crate) use self::in_box::{InBox, Kind};
pub(crate) use self::screens::{has_menu, is_title, page_of_text, without_buttons};
pub(crate) use self::stack::{FirstRow, Row, Stack, rows, stacks};
