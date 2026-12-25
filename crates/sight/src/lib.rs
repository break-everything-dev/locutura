//! Pixels: what has changed, where the lines are, what they say, where the text box is.

mod areas;
mod box_reader;
#[cfg(test)]
mod drawn;
mod error;
mod glance;
mod ink;
mod layout;
pub mod models;
mod networks;
mod page;
mod scene;
mod style;

pub use areas::{AreaFinder, Proposal};
pub use box_reader::{BoxReader, Trouble};
pub use error::SightError;
pub use glance::Glance;
pub use networks::ModelPaths;
pub use scene::{SceneWord, SceneWords};

/// All of it moves to a thread of its own.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<BoxReader>();
    assert_send::<AreaFinder>();
    assert_send::<SceneWords>();
    assert_send::<Glance>();
};
