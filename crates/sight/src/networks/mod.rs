//! The two networks, and what has to be done to pictures before and to numbers after them.
//!
//! | File | Rule |
//! |---|---|
//! | `recogniser` | reads one line |
//! | `letters` | which number means which letter |
//! | `detector` | finds text anywhere on a picture |
//! | `regions` | from a map of what looks like text to rectangles |
//! | `pair` | both of them together, as the rules see them |

mod detector;
mod letters;
mod pair;
mod recogniser;
mod regions;

pub(crate) use self::detector::Detector;
pub(crate) use self::letters::Letters;
pub use self::pair::ModelPaths;
pub(crate) use self::pair::{Networks, Pair};
#[cfg(test)]
pub(crate) use self::recogniser::Letter;
pub(crate) use self::recogniser::{Reading, Recogniser};
pub(crate) use self::regions::Region;
