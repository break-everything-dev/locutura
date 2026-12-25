//! Changes the pace of a recording, to judge it by ear: `pace IN.raw OUT.raw RATE PACE`, with raw
//! 32-bit samples of one channel. Prints how much time it took.

use std::time::{Duration, Instant};
use std::{env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [input, output, rate, pace] = arguments.as_slice() else {
        return Err("usage: pace IN.raw OUT.raw RATE PACE".into());
    };
    let (rate, pace): (u32, f32) = (rate.parse()?, pace.parse()?);
    let sound: Vec<f32> =
        fs::read(input)?.as_chunks().0.iter().map(|bytes| f32::from_le_bytes(*bytes)).collect();

    let (news, _reports) = crossbeam_channel::bounded(8);
    let (feed, mut mixer) = locutura_audio::mixer(rate, news);
    feed.controls().set_pace(pace);
    let seconds = sound.len() as f32 / rate as f32;
    let voice = {
        let feed = feed.clone();
        std::thread::spawn(move || {
            let mut piece = feed.begin(1, rate, 0.0);
            let _ = piece.push(&sound);
            let _ = piece.finish(Duration::ZERO);
        })
    };
    let mut heard = vec![0.0; ((seconds / pace + 0.2) * rate as f32) as usize];
    let started = Instant::now();
    for part in heard.chunks_mut(rate as usize / 100) {
        while feed.controls().waiting() < 0.2 && !voice.is_finished() {
            std::thread::yield_now();
        }
        mixer.fill(part);
    }
    let took = started.elapsed();
    fs::write(output, heard.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<_>>())?;
    eprintln!("{seconds:.1} s of sound took {took:.1?}");
    Ok(())
}
