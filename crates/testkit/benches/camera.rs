//! What it costs to look at a game: `cargo bench -p locutura-testkit --bench camera`. Needs a screen.
//!
//! A game that fills the screen, which should have 1920x1080 pixels, is looked at 15 times a second, at a
//! part of 1280x250 as a text box has it. First the whole picture moves, then nothing does.

use std::{
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use locutura_core::{Picture, PixelArea};
use locutura_platform::{
    PlatformError, Shot, Work, open, processor_time, set_up_process, step_back, targets,
};

const EVERY: Duration = Duration::from_micros(1_000_000 / 15);
const LOOKS: u32 = 15 * 12;

#[expect(clippy::print_stdout, reason = "this is what it is for")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    set_up_process()?;
    step_back(Work::Punctual)?;
    println!("| The game | Shots | New | Middle | 95 % | Longest | Processor, of one core |");
    println!("|---|---|---|---|---|---|---|");
    for (what, options) in [("moves", &["--moving", "--auto", "500"][..]), ("stands still", &["--puppet"])] {
        let game = Game::open(options)?;
        let mut costs = watch(&game)?;
        costs.took.sort_unstable();
        let at = |part: f32| costs.took[((costs.took.len() - 1) as f32 * part) as usize];
        println!(
            "| {what} | {} | {} | {:.0?} | {:.0?} | {:.0?} | {:.2} % |",
            costs.took.len(),
            costs.new,
            at(0.5),
            at(0.95),
            at(1.0),
            costs.processor * 100.0
        );
    }
    Ok(())
}

struct Costs {
    took: Vec<Duration>,
    new: usize,
    /// How much of one core we have used.
    processor: f64,
}

fn watch(game: &Game) -> Result<Costs, Box<dyn std::error::Error>> {
    let target = game.target()?;
    let mut camera = open(&target)?;
    let (width, height) = camera.size();
    let area = PixelArea { left: 320, top: 760, width: 1280, height: 250 }.of(width, height)?;
    eprintln!("{width}x{height}, of which {:?}", area.in_pixels(width, height));
    let mut picture = Picture::default();
    // The first pictures also pay for textures and for opening the window.
    for _ in 0..30 {
        camera.shoot(area, &mut picture)?;
        sleep(EVERY);
    }
    let mut costs = Costs { took: Vec::with_capacity(LOOKS as usize), new: 0, processor: 0.0 };
    let (begun, spent) = (Instant::now(), processor_time()?);
    for look in 0..LOOKS {
        sleep((EVERY * look).saturating_sub(begun.elapsed()));
        let before = Instant::now();
        let shot = camera.shoot(area, &mut picture)?;
        costs.took.push(before.elapsed());
        costs.new += usize::from(shot == Shot::New);
    }
    costs.processor = processor_time()?.saturating_sub(spent).div_duration_f64(begun.elapsed());
    Ok(costs)
}

/// The made-up game, for as long as this exists.
struct Game(Child);

impl Game {
    fn open(options: &[&str]) -> std::io::Result<Self> {
        Command::new(env!("CARGO_BIN_EXE_mock-game"))
            .args(["--size", "1920x1080", "--borderless"])
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map(Self)
    }

    fn target(&self) -> Result<locutura_platform::Target, PlatformError> {
        loop {
            if let Some(target) = targets()?.into_iter().find(|target| target.process == self.0.id()) {
                return Ok(target);
            }
            sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        // It may have been closed by hand.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
