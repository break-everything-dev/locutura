//! What the sound card asks for a hundred times a second.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use crossbeam_channel::Sender;
use rtrb::{Consumer, RingBuffer};

use crate::feed::Feed;
use crate::stretch::Stretch;

/// Seconds of sound that may be ready before it is heard. The voice waits when there is more.
const AHEAD: usize = 20;
/// Pieces of text that may lie in that time.
const MARKS: usize = 256;
/// Seconds in which sound fades out when it is cut or paused, and in again.
const FADE: f32 = 0.035;

/// What is being heard. Sent when it is heard, not when it is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sounding {
    /// The first sound of a piece of text.
    Started(u64),
    /// A piece of text has been heard to its end.
    Ended(u64),
}

/// A place in the stream of samples at which something is to be reported.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    /// The number of the sample.
    pub at: u64,
    pub what: Sounding,
}

/// What can be changed while something is being heard. All of it counts within a few milliseconds.
#[derive(Debug)]
pub struct Controls {
    pace: AtomicU32,
    volume: AtomicU32,
    paused: AtomicBool,
    /// Samples that went into the stream so far.
    pub(crate) written: AtomicU64,
    /// Samples before this one are not to be heard any more.
    pub(crate) cut: AtomicU64,
    /// Samples that have been heard or thrown away.
    read: AtomicU64,
    rate: u32,
}

impl Controls {
    /// 1 is the pace at which the voice was made.
    pub fn set_pace(&self, pace: f32) {
        self.pace.store(pace.to_bits(), Relaxed);
    }

    /// From 0 to 1.
    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.clamp(0.0, 1.0).to_bits(), Relaxed);
    }

    /// Silence, without losing anything.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Relaxed);
    }

    /// Seconds of sound that are ready but have not been heard, at the pace at which they were made.
    pub fn waiting(&self) -> f32 {
        let samples = self.written.load(Relaxed).saturating_sub(self.read.load(Relaxed));
        samples as f32 / self.rate as f32
    }
}

/// Turns what is in the stream into what is heard. Belongs to the callback of the sound card.
pub struct Mixer {
    controls: Arc<Controls>,
    samples: Consumer<f32>,
    marks: Consumer<Mark>,
    news: Sender<Sounding>,
    stretch: Stretch,
    block: Vec<f32>,
    /// How much of `block` has been given away.
    used: usize,
    /// The next sample to come out of the ring.
    next: u64,
    /// Everything before this sample has been dealt with.
    cut: u64,
    /// The volume that is heard at the moment. It follows what is wanted, and never jumps.
    gain: f32,
    /// How far the gain may move with each sample.
    step: f32,
}

/// The two ends of a stream for a sound card that takes `rate` samples a second. What is heard is
/// reported to `news`; reports are lost if nobody takes them out.
pub fn mixer(rate: u32, news: Sender<Sounding>) -> (Feed, Mixer) {
    let (samples_in, samples) = RingBuffer::new(AHEAD * rate as usize);
    let (marks_in, marks) = RingBuffer::new(MARKS);
    let controls = Arc::new(Controls {
        pace: AtomicU32::new(1.0_f32.to_bits()),
        volume: AtomicU32::new(1.0_f32.to_bits()),
        paused: AtomicBool::new(false),
        written: AtomicU64::new(0),
        cut: AtomicU64::new(0),
        read: AtomicU64::new(0),
        rate,
    });
    let stretch = Stretch::new(rate);
    let block = vec![0.0; stretch.block()];
    let mixer = Mixer {
        controls: Arc::clone(&controls),
        samples,
        marks,
        news,
        used: block.len(),
        block,
        stretch,
        next: 0,
        cut: 0,
        gain: 0.0,
        step: 1.0 / (FADE * rate as f32),
    };
    (Feed::new(controls, samples_in, marks_in, rate), mixer)
}

impl Mixer {
    /// Fills `out` with the next samples, one channel.
    pub fn fill(&mut self, out: &mut [f32]) {
        let paused = self.controls.paused.load(Relaxed);
        let volume = f32::from_bits(self.controls.volume.load(Relaxed));
        let cut = self.controls.cut.load(Relaxed);
        let cutting = cut > self.cut;
        let holding = paused || cutting;
        let wanted = if holding { 0.0 } else { volume };
        for sample in out {
            if holding && self.gain == 0.0 {
                *sample = 0.0;
                continue;
            }
            self.gain += (wanted - self.gain).clamp(-self.step, self.step);
            if self.used == self.block.len() {
                self.next_block();
            }
            *sample = self.block[self.used] * self.gain;
            self.used += 1;
        }
        if cutting && self.gain == 0.0 {
            self.drop_until(cut);
        }
        self.controls.read.store(self.next - self.stretch.waiting() as u64, Relaxed);
        self.report();
    }

    fn next_block(&mut self) {
        let pace = f32::from_bits(self.controls.pace.load(Relaxed));
        let (samples, next) = (&mut self.samples, &mut self.next);
        let more = |room: &mut [f32]| {
            let Ok(chunk) = samples.read_chunk(room.len().min(samples.slots())) else { return 0 };
            let (first, second) = chunk.as_slices();
            room[..first.len()].copy_from_slice(first);
            room[first.len()..][..second.len()].copy_from_slice(second);
            let length = chunk.len();
            chunk.commit_all();
            *next += length as u64;
            length
        };
        self.stretch.next(pace, more, &mut self.block);
        self.used = 0;
    }

    /// Throws away everything before a sample, unheard and unreported.
    fn drop_until(&mut self, cut: u64) {
        let there = self.samples.slots();
        let unwanted = usize::try_from(cut.saturating_sub(self.next)).unwrap_or(there).min(there);
        if let Ok(chunk) = self.samples.read_chunk(unwanted) {
            chunk.commit_all();
            self.next += unwanted as u64;
        }
        if self.next < cut {
            return; // The rest is still on its way through the ring.
        }
        self.stretch.clear();
        self.used = self.block.len();
        while self.marks.peek().is_ok_and(|mark| mark.at < cut) {
            let _ = self.marks.pop();
        }
        self.cut = cut;
    }

    fn report(&mut self) {
        let heard = self.next - self.stretch.waiting() as u64;
        while let Ok(mark) = self.marks.peek().copied() {
            if mark.at > heard || mark.at < self.cut {
                break;
            }
            let _ = self.news.try_send(mark.what);
            let _ = self.marks.pop();
        }
    }
}
