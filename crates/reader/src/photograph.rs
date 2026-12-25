//! Small pictures for people and for models that see.

use base64::prelude::{BASE64_STANDARD, Engine as _};
use locutura_core::{PIXEL, Picture};

/// Makes a picture smaller until it fits, and writes it as a PNG.
pub fn png_within(picture: &Picture, widest: u32, highest: u32) -> Result<Vec<u8>, String> {
    let (width, height) = (picture.width(), picture.height());
    if picture.is_empty() {
        return Err("There is no picture of the game yet.".to_owned());
    }
    let scale = f64::from(widest) / f64::from(width);
    let scale = scale.min(f64::from(highest) / f64::from(height)).min(1.0);
    let small = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    let (across, down) = (small(width), small(height));
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, across, down);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let colours = shrunk(picture, across, down);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&colours))
        .map_err(|error| format!("The picture could not be written: {error}."))?;
    Ok(png)
}

/// As it travels in a line of text.
pub fn as_text(png: &[u8]) -> String {
    BASE64_STANDARD.encode(png)
}

/// Averages the pixels that become one. Red, green and blue, three bytes for each pixel.
fn shrunk(picture: &Picture, across: u32, down: u32) -> Vec<u8> {
    let edge =
        |place: u32, of: u32, length: u32| (u64::from(place) * u64::from(length) / u64::from(of)) as u32;
    let mut colours = Vec::with_capacity((across * down) as usize * 3);
    for y in 0..down {
        let rows = edge(y, down, picture.height())..edge(y + 1, down, picture.height());
        for x in 0..across {
            let columns =
                edge(x, across, picture.width()) as usize..edge(x + 1, across, picture.width()) as usize;
            let mut sum = [0_u32; 3];
            for row in rows.clone() {
                let row = &picture.row(row)[columns.start * PIXEL..columns.end * PIXEL];
                for pixel in row.as_chunks::<PIXEL>().0 {
                    sum = [0, 1, 2].map(|part| sum[part] + u32::from(pixel[part]));
                }
            }
            let count = (rows.len() * columns.len()) as u32;
            // The screen has blue first.
            colours.extend([2, 1, 0].map(|part| (sum[part] / count) as u8));
        }
    }
    colours
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blue on the left, red on the right.
    fn flag() -> Picture {
        let mut picture = Picture::new(100, 40);
        for (at, pixel) in picture.reset(100, 40).as_chunks_mut::<PIXEL>().0.iter_mut().enumerate() {
            *pixel = if at % 100 < 50 { [255, 0, 0, 0] } else { [0, 0, 200, 0] };
        }
        picture
    }

    fn read(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut colours = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut colours).unwrap();
        (info.width, info.height, colours)
    }

    #[test]
    fn a_picture_becomes_smaller_and_keeps_its_shape_and_colours() {
        let (width, height, colours) = read(&png_within(&flag(), 20, 100).unwrap());
        assert_eq!((width, height), (20, 8));
        assert_eq!(colours[..3], [0, 0, 255]);
        assert_eq!(colours[19 * 3..20 * 3], [200, 0, 0]);
    }

    #[test]
    fn it_never_becomes_larger() {
        assert_eq!(read(&png_within(&flag(), 1000, 1000).unwrap()).0, 100);
        assert_eq!(read(&png_within(&flag(), 1000, 10).unwrap()).1, 10);
        assert!(png_within(&Picture::default(), 10, 10).is_err());
    }
}
