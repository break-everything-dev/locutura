//! Reads a folder of pictures as if somebody played the game, and tells what was understood when, and
//! what it cost.
//!
//! ```bash
//! cargo run --release -p locutura-testkit --bin mock-game -- --headless frames --every 33
//! cargo run --release -p locutura-sight --example read_frames -- frames
//! ```
//!
//! The pictures are PNG files, in the order of their names. `012-00850.png` is page 12 of the game after
//! 850 ms, as the made-up game names them; with other names a picture follows every `--every` ms. The
//! folder with the networks and the library that runs them come from the environment, as they do for the
//! tests: see `docs/sight.md`.

#![expect(clippy::print_stdout, reason = "that is what it is for")]

use std::{
    error::Error,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use locutura_core::{Areas, Look, Moment, PIXEL, Picture};
use locutura_onnx::Runtime;
use locutura_sight::{AreaFinder, BoxReader, ModelPaths};

/// How long a page stays after its last picture.
const PAUSE: Duration = Duration::from_millis(1500);

const USAGE: &str = "read_frames FOLDER [--every MS] [--model small|tiny]";

struct Options {
    folder: PathBuf,
    every: Duration,
    model: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = options()?;
    let models = PathBuf::from(std::env::var("LOCUTURA_MODELS")?);
    let runtime = Runtime::open(Path::new(&std::env::var("LOCUTURA_ONNXRUNTIME")?))?;
    let frames = frames(&options)?;

    let areas = areas(AreaFinder::open(&runtime, &models.join("detector.onnx"))?, &frames)?;
    println!("The text box: {:?}\nThe name plate: {:?}\n", areas.text, areas.name);

    let mut game = Game {
        reader: BoxReader::open(
            &runtime,
            &ModelPaths {
                lines: models.join(format!("{}.onnx", options.model)),
                letters: models.join(format!("{}.yml", options.model)),
                detector: models.join("detector.onnx"),
            },
        )?,
        areas,
        busy: Duration::ZERO,
        costs: Vec::new(),
        words: 0,
        on_page: 0,
    };
    for (at, file) in frames.iter().enumerate() {
        let next = frames.get(at + 1).map_or(file.at + PAUSE, |next| next.at);
        game.show(&picture(&file.path)?, file.at, next)?;
    }
    game.tell(frames.last().map_or(Duration::ZERO, |last| last.at + PAUSE));
    Ok(())
}

/// The reader at its work, and what it costs.
struct Game {
    reader: BoxReader,
    areas: Areas,
    busy: Duration,
    /// How long each look has taken that had nothing to read.
    costs: Vec<Duration>,
    /// How many words the pages before this one had, and how many this one has so far.
    words: usize,
    on_page: usize,
}

impl Game {
    /// Shows a picture from one moment to another.
    fn show(&mut self, screen: &Picture, from: Duration, until: Duration) -> Result<(), Box<dyn Error>> {
        let text = self.areas.text.ok_or("no text box")?.in_pixels(screen.width(), screen.height());
        let name = self.areas.name.map(|name| screen.part(name.in_pixels(screen.width(), screen.height())));
        let text = screen.part(text);
        let mut at = Some(Moment(from));
        while let Some(now) = at.filter(|now| now.0 < until) {
            let begin = Instant::now();
            let look = self.reader.look(&text, name.as_ref(), now)?;
            let took = begin.elapsed();
            self.busy += took;
            match look {
                Some(look) => self.report(&look, took),
                None => self.costs.push(took),
            }
            at = self.reader.due();
        }
        Ok(())
    }

    fn report(&mut self, look: &Look, took: Duration) {
        if look.fresh_page || look.is_empty() {
            self.words += std::mem::take(&mut self.on_page);
        }
        if look.fresh_page {
            println!();
        }
        let lines: Vec<_> = look
            .lines
            .iter()
            .map(|line| line.words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" "))
            .collect();
        self.on_page = look.words().count();
        println!(
            "{:7.2} s {:6.1} ms  {}{} {}",
            look.at.0.as_secs_f32(),
            took.as_secs_f32() * 1000.0,
            look.name.as_deref().map(|name| format!("{name}: ")).unwrap_or_default(),
            lines.join(" / "),
            if look.still { "." } else { "…" },
        );
    }

    fn tell(&mut self, length: Duration) {
        self.costs.sort();
        let median = self.costs.get(self.costs.len() / 2).copied().unwrap_or_default();
        println!(
            "\n{} words in {:.0} s of the game. Busy for {:.0} ms: {:.1} % of the time. A look without news \
             takes {:.2} ms.",
            self.words + self.on_page,
            length.as_secs_f32(),
            self.busy.as_secs_f32() * 1000.0,
            100.0 * self.busy.as_secs_f32() / length.as_secs_f32(),
            median.as_secs_f32() * 1000.0,
        );
        if let Some(trouble) = self.reader.trouble() {
            println!("{trouble}");
        }
    }
}

struct Frame {
    at: Duration,
    path: PathBuf,
}

/// The pictures of a folder and when they are shown.
fn frames(options: &Options) -> Result<Vec<Frame>, Box<dyn Error>> {
    let mut paths: Vec<_> =
        std::fs::read_dir(&options.folder)?.map(|entry| Ok(entry?.path())).collect::<std::io::Result<_>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "png"));
    paths.sort();
    let mut frames: Vec<Frame> = Vec::with_capacity(paths.len());
    let (mut page, mut began) = (None, Duration::ZERO);
    for path in paths {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let numbers =
            stem.split_once('-').and_then(|(page, at)| Some((page.parse::<u32>().ok()?, at.parse().ok()?)));
        let last = frames.last().map(|frame| frame.at);
        let at = match numbers {
            Some((of, at)) => {
                if page != Some(of) {
                    (page, began) = (Some(of), last.map_or(Duration::ZERO, |last| last + PAUSE));
                }
                began + Duration::from_millis(at)
            }
            None => last.map_or(Duration::ZERO, |last| last + options.every),
        };
        frames.push(Frame { at, path });
    }
    if frames.is_empty() { Err("There are no PNG files in this folder.".into()) } else { Ok(frames) }
}

/// Looks for the text box on a few pictures and takes the proposal that is most likely. One with a name
/// plate is better, because not everything is said by somebody.
fn areas(mut finder: AreaFinder, frames: &[Frame]) -> Result<Areas, Box<dyn Error>> {
    let mut best: Option<(f32, Areas)> = None;
    for frame in frames.iter().step_by((frames.len() / 12).max(1)) {
        let Some(proposal) = finder.find(&picture(&frame.path)?)? else { continue };
        let worth = proposal.confidence + if proposal.areas.name.is_some() { 0.2 } else { 0.0 };
        if best.is_none_or(|(best, _)| worth > best) {
            best = Some((worth, proposal.areas));
        }
    }
    Ok(best.ok_or("No text box can be found.")?.1)
}

/// Loads a picture, whatever its colours.
fn picture(file: &Path) -> Result<Picture, Box<dyn Error>> {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(file)?));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut colours = vec![0; reader.output_buffer_size().ok_or("The picture is too large.")?];
    let info = reader.next_frame(&mut colours)?;
    let channels = info.color_type.samples();
    let mut picture = Picture::default();
    let pixels = picture.reset(info.width, info.height).as_chunks_mut::<PIXEL>().0;
    for (pixel, colour) in pixels.iter_mut().zip(colours.chunks_exact(channels)) {
        let (red, green, blue) =
            if channels < 3 { (colour[0], colour[0], colour[0]) } else { (colour[0], colour[1], colour[2]) };
        *pixel = [blue, green, red, 0];
    }
    Ok(picture)
}

fn options() -> Result<Options, lexopt::Error> {
    use lexopt::prelude::*;

    let mut parser = lexopt::Parser::from_env();
    let (mut folder, mut every, mut model) = (None, 33, "small".to_owned());
    while let Some(argument) = parser.next()? {
        match argument {
            Value(value) if folder.is_none() => folder = Some(PathBuf::from(value)),
            Long("every") => every = parser.value()?.parse()?,
            Long("model") => model = parser.value()?.string()?,
            _ => return Err(argument.unexpected()),
        }
    }
    let folder = folder.ok_or(USAGE)?;
    Ok(Options { folder, every: Duration::from_millis(every), model })
}
