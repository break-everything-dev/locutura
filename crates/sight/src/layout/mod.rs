//! How lines of text stand to each other: which of them belong to one text, and which is a name.

mod in_box;
mod stack;

pub(crate) use self::in_box::{InBox, Kind};
pub(crate) use self::stack::{FirstRow, Row, Stack, rows, stacks};
