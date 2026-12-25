//! Pictures in a folder, each with a file that says what can be read on it.

use std::{fs::File, io::BufWriter, path::Path, time::Duration};

use locutura_core::{PIXEL, Picture};
use locutura_testkit::Truth;

use crate::options::Options;

/// Writes the whole story: every complete line, or a picture for every so many milliseconds.
pub fn write(options: &Options, folder: &Path) -> Result<(), String> {
    let in_folder =
        |why: std::io::Error| format!("The folder “{}” cannot be written to: {why}", folder.display());
    std::fs::create_dir_all(folder).map_err(in_folder)?;
    let mut stage = options.stage();
    let mut picture = Picture::default();
    for beat in 0..options.story.beats.len() {
        let complete = stage.typing_time(beat);
        let every = options.every.filter(|every| !every.is_zero());
        let before =
            every.map(|every| (1..).map(move |number| every * number).take_while(|&at| at < complete));
        for at in before.into_iter().flatten().chain([complete]) {
            let truth = stage.draw(beat, at, &mut picture);
            write_one(folder, at, &truth, &picture).map_err(in_folder)?;
        }
    }
    Ok(())
}

fn write_one(folder: &Path, at: Duration, truth: &Truth, picture: &Picture) -> std::io::Result<()> {
    let name = format!("{:03}-{:05}", truth.beat, at.as_millis());
    write_png(&folder.join(&name).with_extension("png"), picture)?;
    let file = BufWriter::new(File::create(folder.join(&name).with_extension("json"))?);
    serde_json::to_writer_pretty(file, truth).map_err(Into::into)
}

fn write_png(file: &Path, picture: &Picture) -> std::io::Result<()> {
    let mut encoder =
        png::Encoder::new(BufWriter::new(File::create(file)?), picture.width(), picture.height());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let (pixels, _) = picture.bytes().as_chunks::<PIXEL>();
    let colours: Vec<u8> = pixels.iter().flat_map(|&[blue, green, red, _]| [red, green, blue]).collect();
    encoder.write_header()?.write_image_data(&colours)?;
    Ok(())
}
