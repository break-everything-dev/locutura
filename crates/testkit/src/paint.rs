//! A thin layer over `tiny-skia`: shapes in the units of a picture that is always 720 high.

use locutura_core::Picture;
use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point,
    RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform,
};

/// The height of every picture, in the units in which it is drawn.
pub const HEIGHT: f32 = 720.0;

/// A colour. `tiny-skia` stores red first and a [`Picture`] blue, so the two change places here, once,
/// instead of in every pixel later.
pub fn colour(rgb: u32, opacity: f32) -> Color {
    let [_, red, green, blue] = rgb.to_be_bytes();
    let mut colour = Color::from_rgba8(blue, green, red, 255);
    colour.set_alpha(opacity.clamp(0.0, 1.0));
    colour
}

/// A curve between -1 and 1 that repeats itself with every whole number. Made of parabolas, because
/// sines are not the same to the last bit on every system.
pub fn wave(turns: f32) -> f32 {
    let along = turns - turns.floor();
    if along < 0.5 { 16.0 * along * (0.5 - along) } else { -16.0 * (along - 0.5) * (1.0 - along) }
}

/// Scattered numbers from 0 to 1 that are the same every time.
pub fn scatter(number: u32) -> f32 {
    let mut hash = number.wrapping_mul(0x9E37_79B9);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x85EB_CA6B);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xC2B2_AE35);
    ((hash ^ (hash >> 16)) >> 8) as f32 / 16_777_216.0
}

/// A picture that is being painted.
pub struct Canvas<'a> {
    pixels: PixmapMut<'a>,
    /// Pixels in a unit.
    scale: f32,
}

impl<'a> Canvas<'a> {
    /// A canvas over a picture, or nothing if the picture has no pixels.
    pub fn over(picture: &'a mut Picture) -> Option<Self> {
        let (width, height) = (picture.width(), picture.height());
        let bytes = picture.reset(width, height);
        let pixels = PixmapMut::from_bytes(bytes, width, height)?;
        Some(Self { pixels, scale: height as f32 / HEIGHT })
    }

    /// The width in units. The height is always [`HEIGHT`].
    pub fn width(&self) -> f32 {
        self.pixels.width() as f32 / self.scale
    }

    /// Fills a shape with a colour.
    pub fn fill(&mut self, shape: Option<&Path>, colour: Color) {
        self.fill_with(shape, Shader::SolidColor(colour));
    }

    /// Fills a shape from the top to the bottom with colours that run into each other.
    pub fn fill_down(&mut self, shape: Option<&Path>, colours: &[(f32, Color)]) {
        let Some(bounds) = shape.map(Path::bounds) else { return };
        let stops = colours.iter().map(|&(at, colour)| GradientStop::new(at, colour)).collect();
        let (start, end) = (Point::from_xy(0.0, bounds.top()), Point::from_xy(0.0, bounds.bottom()));
        if let Some(shader) = LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity()) {
            self.fill_with(shape, shader);
        }
    }

    /// Light that fades with the distance.
    pub fn glow(&mut self, x: f32, y: f32, radius: f32, colour: Color) {
        let mut middle = colour;
        middle.set_alpha(colour.alpha() * 0.32);
        let mut nothing = colour;
        nothing.set_alpha(0.0);
        let stops = vec![
            GradientStop::new(0.0, colour),
            GradientStop::new(0.4, middle),
            GradientStop::new(1.0, nothing),
        ];
        let at = Point::from_xy(x, y);
        let shader = RadialGradient::new(at, 0.0, at, radius, stops, SpreadMode::Pad, Transform::identity());
        if let Some(shader) = shader {
            self.fill_with(circle(x, y, radius).as_ref(), shader);
        }
    }

    /// Draws a line along a shape.
    pub fn stroke(&mut self, shape: Option<&Path>, colour: Color, thickness: f32) {
        let Some(shape) = shape else { return };
        let stroke = Stroke {
            width: thickness,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Stroke::default()
        };
        self.pixels.stroke_path(shape, &paint(Shader::SolidColor(colour)), &stroke, self.units(), None);
    }

    /// Fills a shape that is given in units of its own, enlarged and moved to its place.
    pub fn stamp(&mut self, shape: &Path, x: f32, y: f32, size: f32, colour: Color) {
        let place = self.units().pre_translate(x, y).pre_scale(size, size);
        self.pixels.fill_path(shape, &paint(Shader::SolidColor(colour)), FillRule::Winding, place, None);
    }

    fn fill_with(&mut self, shape: Option<&Path>, shader: Shader<'_>) {
        let Some(shape) = shape else { return };
        self.pixels.fill_path(shape, &paint(shader), FillRule::Winding, self.units(), None);
    }

    fn units(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }
}

fn paint(shader: Shader<'_>) -> Paint<'_> {
    Paint { shader, anti_alias: true, blend_mode: BlendMode::SourceOver, ..Paint::default() }
}

/// A rectangle.
pub fn block(left: f32, top: f32, width: f32, height: f32) -> Option<Path> {
    Rect::from_xywh(left, top, width, height).map(PathBuilder::from_rect)
}

/// A circle.
pub fn circle(x: f32, y: f32, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(x, y, radius)
}

/// An ellipse.
pub fn oval(x: f32, y: f32, across: f32, down: f32) -> Option<Path> {
    Rect::from_xywh(x - across, y - down, across * 2.0, down * 2.0).and_then(PathBuilder::from_oval)
}

/// A rectangle with round corners.
pub fn rounded(left: f32, top: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let (right, bottom) = (left + width, top + height);
    let bend = radius * 0.448; // Makes a cubic curve as good as a quarter of a circle.
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - bend, top, right, top + bend, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(right, bottom - bend, right - bend, bottom, right - radius, bottom);
    path.line_to(left + radius, bottom);
    path.cubic_to(left + bend, bottom, left, bottom - bend, left, bottom - radius);
    path.line_to(left, top + radius);
    path.cubic_to(left, top + bend, left + bend, top, left + radius, top);
    path.close();
    path.finish()
}

/// A shape with straight edges.
pub fn polygon(corners: &[(f32, f32)]) -> Option<Path> {
    let mut path = PathBuilder::new();
    let (&(x, y), rest) = corners.split_first()?;
    path.move_to(x, y);
    for &(x, y) in rest {
        path.line_to(x, y);
    }
    path.close();
    path.finish()
}

/// A closed shape through the middles between its corners, without any edges.
pub fn smooth(corners: &[(f32, f32)]) -> Option<Path> {
    let middle = |a: (f32, f32), b: (f32, f32)| (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
    let (&last, &first) = (corners.last()?, corners.first()?);
    let mut path = PathBuilder::new();
    let start = middle(last, first);
    path.move_to(start.0, start.1);
    for (number, &corner) in corners.iter().enumerate() {
        let next = middle(corner, corners[(number + 1) % corners.len()]);
        path.quad_to(corner.0, corner.1, next.0, next.1);
    }
    path.close();
    path.finish()
}

/// Hills from the left edge to the right one, `top` high, each `length` long.
pub fn hills(width: f32, top: f32, height: f32, length: f32, shift: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(-length, HEIGHT);
    let mut x = -length;
    while x < width + length {
        let y =
            top + height * wave((x / length + shift) * 0.37) * 0.6 + height * wave(x / length + shift) * 0.4;
        path.line_to(x, y);
        x += 6.0;
    }
    path.line_to(width + length, HEIGHT);
    path.close();
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_arrive_as_a_picture_has_them() {
        let mut picture = Picture::new(2, 2);
        Canvas::over(&mut picture)
            .unwrap()
            .fill(block(0.0, 0.0, 720.0, 720.0).as_ref(), colour(0x11_22_33, 1.0));
        assert_eq!(&picture.bytes()[..4], [0x33, 0x22, 0x11, 0xFF]);
    }

    #[test]
    fn a_wave_goes_up_and_down() {
        assert!((wave(0.25) - 1.0).abs() < 1e-6 && (wave(0.75) + 1.0).abs() < 1e-6);
        assert!(wave(0.0).abs() < 1e-6 && wave(-3.5).abs() < 1e-6);
    }

    #[test]
    fn scattered_numbers_stay_between_nothing_and_one() {
        assert!((0..10_000).map(scatter).all(|number| (0.0..1.0).contains(&number)));
    }
}
