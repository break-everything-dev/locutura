use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A part of the game's picture, in fractions of its width and height.
///
/// Fractions rather than pixels, because players change the resolution, and because a profile that
/// somebody else made should fit their screen as well.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawArea", into = "RawArea")]
pub struct Area {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

/// The same part in pixels of one particular picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelArea {
    /// Distance from the left edge.
    pub left: u32,
    /// Distance from the top edge.
    pub top: u32,
    /// Width, at least 1.
    pub width: u32,
    /// Height, at least 1.
    pub height: u32,
}

/// Why something is not an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error(
    "An area needs a left and top edge inside the picture and a width and height above zero, all as fractions of it."
)]
pub struct AreaError;

impl Area {
    /// The whole picture.
    pub const WHOLE: Self = Self { left: 0.0, top: 0.0, width: 1.0, height: 1.0 };

    /// An area from its edges and size. What reaches beyond the picture is cut off.
    pub fn new(left: f32, top: f32, width: f32, height: f32) -> Result<Self, AreaError> {
        if ![left, top, width, height].into_iter().all(f32::is_finite) {
            return Err(AreaError);
        }
        let (right, bottom) = ((left + width).min(1.0), (top + height).min(1.0));
        let (left, top) = (left.max(0.0), top.max(0.0));
        let area = Self { left, top, width: right - left, height: bottom - top };
        if area.width > 0.0 && area.height > 0.0 { Ok(area) } else { Err(AreaError) }
    }

    /// Distance from the left edge, 0 to 1.
    pub const fn left(self) -> f32 {
        self.left
    }

    /// Distance from the top edge, 0 to 1.
    pub const fn top(self) -> f32 {
        self.top
    }

    /// Width, above 0 and at most 1.
    pub const fn width(self) -> f32 {
        self.width
    }

    /// Height, above 0 and at most 1.
    pub const fn height(self) -> f32 {
        self.height
    }

    /// Whether most of a smaller area lies in this one: its middle does.
    pub fn holds(self, small: Self) -> bool {
        let (x, y) = (small.left + small.width / 2.0, small.top + small.height / 2.0);
        (self.left..self.left + self.width).contains(&x) && (self.top..self.top + self.height).contains(&y)
    }

    /// The pixels of this area in a picture of that size; at least one pixel, always inside.
    pub fn in_pixels(self, width: u32, height: u32) -> PixelArea {
        let along = |start: f32, length: f32, whole: u32| {
            let whole = whole.max(1);
            let first = ((start * whole as f32).round() as u32).min(whole - 1);
            let last = (((start + length) * whole as f32).round() as u32).clamp(first + 1, whole);
            (first, last - first)
        };
        let (left, width) = along(self.left, self.width, width);
        let (top, height) = along(self.top, self.height, height);
        PixelArea { left, top, width, height }
    }
}

impl PixelArea {
    /// The fractions this is of a picture of that size.
    pub fn of(self, width: u32, height: u32) -> Result<Area, AreaError> {
        let (across, down) = (width as f32, height as f32);
        Area::new(
            self.left as f32 / across,
            self.top as f32 / down,
            self.width as f32 / across,
            self.height as f32 / down,
        )
    }
}

/// An area as it is written down, before anybody has checked it: profiles come from strangers.
#[derive(Serialize, Deserialize)]
struct RawArea {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl TryFrom<RawArea> for Area {
    type Error = AreaError;

    fn try_from(raw: RawArea) -> Result<Self, AreaError> {
        Self::new(raw.left, raw.top, raw.width, raw.height)
    }
}

impl From<Area> for RawArea {
    fn from(area: Area) -> Self {
        Self { left: area.left, top: area.top, width: area.width, height: area.height }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_fits_every_resolution() {
        let box_at_the_bottom = Area::new(0.1, 0.75, 0.8, 0.25).unwrap();
        assert_eq!(
            box_at_the_bottom.in_pixels(1280, 720),
            PixelArea { left: 128, top: 540, width: 1024, height: 180 }
        );
        assert_eq!(
            box_at_the_bottom.in_pixels(3840, 2160),
            PixelArea { left: 384, top: 1620, width: 3072, height: 540 }
        );
    }

    #[test]
    fn what_reaches_beyond_the_picture_is_cut_off() {
        let area = Area::new(-0.5, 0.9, 1.0, 0.5).unwrap();
        assert_eq!(area.in_pixels(100, 100), PixelArea { left: 0, top: 90, width: 50, height: 10 });
    }

    #[test]
    fn an_area_without_size_is_none() {
        assert_eq!(Area::new(0.5, 0.5, 0.0, 0.1), Err(AreaError));
        assert_eq!(Area::new(1.5, 0.5, 0.2, 0.1), Err(AreaError));
        assert_eq!(Area::new(f32::NAN, 0.0, 0.5, 0.5).map(Area::width), Err(AreaError));
    }

    #[test]
    fn the_smallest_area_still_has_a_pixel() {
        let sliver = Area::new(0.9999, 0.9999, 0.0001, 0.0001).unwrap();
        assert_eq!(sliver.in_pixels(64, 64), PixelArea { left: 63, top: 63, width: 1, height: 1 });
    }
}
