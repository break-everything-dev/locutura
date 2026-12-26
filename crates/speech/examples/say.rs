//! Has something said and tells how long it took. What is said is thrown away, as everywhere in Locutura, unless
//! somebody wants to listen to it.
//!
//! ```text
//! say ENGINE VOICE TEXT…                   one line
//! say ENGINE VOICE --lines FILE            every line of a file
//! say --keep FOLDER ENGINE VOICE …         the same, and writes it to FOLDER/00.wav, 01.wav …
//! ```
//!
//! `LOCUTURA_ONNXRUNTIME` is the library, `LOCUTURA_MODELS` the folder with the files of Phonon. Times are processor
//! time where the system tells it, and so do not depend on what else the computer is doing.
#![allow(clippy::print_stdout, reason = "that is what it is for")]

use std::{env, error::Error, fs, ops::ControlFlow, path::Path, time::Instant};

use locutura_onnx::Runtime;
use locutura_speech::{Line, open};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (folder, arguments) = match arguments.as_slice() {
        [flag, folder, rest @ ..] if flag == "--keep" => (Some(Path::new(folder)), rest),
        all => (None, all),
    };
    let [engine, voice, text @ ..] = arguments else {
        return Err("Usage: say [--keep FOLDER] ENGINE VOICE TEXT… | say … --lines FILE".into());
    };
    let lines: Vec<String> = match text {
        [flag, file] if flag == "--lines" => fs::read_to_string(file)?.lines().map(str::to_owned).collect(),
        words => vec![words.join(" ")],
    };
    let runtime = Runtime::open(Path::new(&env::var("LOCUTURA_ONNXRUNTIME")?))?;
    let models = env::var("LOCUTURA_MODELS").unwrap_or_default();
    let (clock, before) = (Clock::start(), memory());
    let mut engine = open(engine, Some(&runtime), Path::new(&models))?;
    println!("opened in {:.0} ms", clock.milliseconds());
    let clock = Clock::start();
    engine.prepare(voice)?;
    println!("voice ready in {:.0} ms", clock.milliseconds());
    if let Some(folder) = folder {
        fs::create_dir_all(folder)?;
    }
    let rate = engine.sample_rate();
    let (mut firsts, mut spent, mut seconds) = (Vec::new(), 0.0, 0.0);
    for (number, text) in lines.iter().enumerate() {
        let (mut samples, mut first) = (Vec::new(), None);
        let clock = Clock::start();
        let line = Line { text, voice, pace: 1.0, ends_sentence: true };
        engine.speak(&line, &mut |sound| {
            first.get_or_insert_with(|| clock.milliseconds());
            samples.extend_from_slice(sound);
            ControlFlow::Continue(())
        })?;
        let (first, all) = (first.unwrap_or_default(), clock.milliseconds());
        println!(
            "{number:02}  first {first:5.1} ms  all {all:6.1} ms  {:5.2} s  {text}",
            samples.len() as f32 / rate as f32
        );
        if let Some(folder) = folder {
            write(&folder.join(format!("{number:02}.wav")), rate, &samples)?;
        }
        firsts.push(first);
        spent += all / 1000.0;
        seconds += samples.len() as f32 / rate as f32;
    }
    firsts.sort_by(f32::total_cmp);
    let at = |share: usize| firsts[(firsts.len() * share / 100).min(firsts.len() - 1)];
    println!(
        "first sound: median {:.1} ms, 95 of 100 within {:.1} ms; {:.3} s of computing for a second of speech; {} MB",
        at(50),
        at(95),
        spent / seconds.max(0.01),
        memory().saturating_sub(before),
    );
    Ok(())
}

/// Counts the time that this thread has had a processor, or the time on the wall where that is not known.
struct Clock {
    processor: Option<u64>,
    wall: Instant,
}

impl Clock {
    fn start() -> Self {
        Self { processor: processor_time(), wall: Instant::now() }
    }

    fn milliseconds(&self) -> f32 {
        match (self.processor, processor_time()) {
            (Some(start), Some(now)) => (now - start) as f32 / 1e6,
            _ => self.wall.elapsed().as_secs_f32() * 1000.0,
        }
    }
}

/// In nanoseconds, for this thread. The networks run on it as well.
fn processor_time() -> Option<u64> {
    fs::read_to_string("/proc/thread-self/schedstat").ok()?.split(' ').next()?.parse().ok()
}

/// What the process holds, in megabytes.
fn memory() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    line.and_then(|line| line.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// A WAV file with one channel of 16 bits.
fn write(path: &Path, rate: u32, samples: &[f32]) -> std::io::Result<()> {
    let bytes = samples.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1, 0, 1, 0]);
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend([2, 0, 16, 0]);
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| ((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    fs::write(path, file)
}
