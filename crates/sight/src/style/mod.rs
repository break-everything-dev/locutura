//! Learns how the letters of a game look, from places at which the detector has found text.
//!
//! | File | Rule |
//! |---|---|
//! | `colours` | which colours the letters may have |
//! | `ink` | which of them it is |
//! | `blank` | how wide the gap between two words is |

mod blank;
mod colours;
mod ink;

pub(crate) use self::blank::Blanks;
pub(crate) use self::ink::learn_ink;

use crate::networks::Region;

/// The size of the letters in these lines, and the lines that have it. Long lines count most, so that a
/// marker or the entry of a menu does not decide.
pub(crate) fn learn_size(regions: &[Region]) -> Option<(f32, Vec<Region>)> {
    /// The detector's rectangles are higher than the letters in them.
    const LETTERS: f32 = 0.78;

    let mut by_height: Vec<_> = regions.iter().filter(|region| region.is_level()).copied().collect();
    by_height.sort_by(|one, other| one.height.total_cmp(&other.height));
    let half = by_height.iter().map(|region| region.width).sum::<f32>() / 2.0;
    let mut length = 0.0;
    let middle = by_height
        .iter()
        .find(|region| {
            length += region.width;
            length >= half
        })?
        .height;
    by_height.retain(|region| (0.6..1.6).contains(&(region.height / middle)));
    Some((LETTERS * middle, by_height))
}
