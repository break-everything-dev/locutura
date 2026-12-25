//! What the sound card asks for a hundred times a second.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use crossbeam_channel::Sender;
use rtrb::{Consumer, RingBuffer};

use crate::feed::Feed;
use crate::stretch::Stretch;

/// Seconds of sound that may be ready before it is heard. The voice waits when there is more.
const AHEAD: usize = 20;
/// Pieces of text that may lie in that time, and cuts that may be waiting.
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
    /// Samples that have been heard or thrown away.
    pub(crate) read: AtomicU64,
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
    source: Source,
    skips: Consumer<Range<u64>>,
    news: Sender<Sounding>,
    stretch: Stretch,
    block: Vec<f32>,
    /// How much of `block` has been given away.
    used: usize,
    /// The volume that is heard at the moment. It follows what is wanted, and never jumps.
    gain: f32,
    /// How far the gain may move with each sample.
    step: f32,
}

/// The stream as it comes out of the rings, without what has been cut.
struct Source {
    samples: Consumer<f32>,
    marks: Consumer<Mark>,
    /// The next sample to come out of the ring.
    next: u64,
    /// What is not to be heard, in order, without overlaps. Never grows beyond its capacity.
    unwanted: Vec<Range<u64>>,
    /// Whether the first of them is just being faded out, so that it still has to be read.
    fading: bool,
}

/// The two ends of a stream for a sound card that takes `rate` samples a second. What is heard is
/// reported to `news`; reports are lost if nobody takes them out.
pub fn mixer(rate: u32, news: Sender<Sounding>) -> (Feed, Mixer) {
    let (samples_in, samples) = RingBuffer::new(AHEAD * rate as usize);
    let (marks_in, marks) = RingBuffer::new(MARKS);
    let (skips_in, skips) = RingBuffer::new(MARKS);
    let controls = Arc::new(Controls {
        pace: AtomicU32::new(1.0_f32.to_bits()),
        volume: AtomicU32::new(1.0_f32.to_bits()),
        paused: AtomicBool::new(false),
        written: AtomicU64::new(0),
        read: AtomicU64::new(0),
        rate,
    });
    let stretch = Stretch::new(rate);
    let block = vec![0.0; stretch.block()];
    let mixer = Mixer {
        controls: Arc::clone(&controls),
        source: Source { samples, marks, next: 0, unwanted: Vec::with_capacity(MARKS), fading: false },
        skips,
        news,
        used: block.len(),
        block,
        stretch,
        gain: 0.0,
        step: 1.0 / (FADE * rate as f32),
    };
    (Feed::new(controls, samples_in, marks_in, skips_in, rate), mixer)
}

impl Mixer {
    /// Fills `out` with the next samples, one channel.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.take_cuts();
        let paused = self.controls.paused.load(Relaxed);
        let volume = f32::from_bits(self.controls.volume.load(Relaxed));
        let holding = paused || self.source.fading;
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
        if self.source.fading && self.gain == 0.0 {
            self.source.fading = false;
            self.stretch.clear();
            self.used = self.block.len();
            self.source.jump(&self.news);
        }
        self.controls.read.store(self.heard(), Relaxed);
        self.source.report(self.heard(), &self.news);
    }

    /// The first sample that has not been heard yet.
    fn heard(&self) -> u64 {
        self.source.next - self.stretch.waiting() as u64
    }

    /// Finds out what is not wanted any more, and whether that is being heard at the moment.
    fn take_cuts(&mut self) {
        while let Ok(skip) = self.skips.pop() {
            self.source.refuse(skip);
        }
        let heard = self.heard();
        self.source.unwanted.retain(|skip| skip.end > heard);
        let begins = self.source.unwanted.first().map(|first| first.start);
        self.source.fading = begins.is_some_and(|begins| begins <= heard);
        if let Some(begins) = begins.filter(|begins| (heard + 1..self.source.next).contains(begins)) {
            // The pace changer has looked ahead into it.
            let too_far = self.source.next - begins;
            self.stretch.give_back(too_far as usize);
            self.source.next = begins;
            self.source.jump_from(too_far, &self.news);
        }
    }

    fn next_block(&mut self) {
        let pace = f32::from_bits(self.controls.pace.load(Relaxed));
        let (source, news) = (&mut self.source, &self.news);
        self.stretch.next(pace, |room| source.read(room, news), &mut self.block);
        self.used = 0;
    }
}

impl Source {
    /// Notes that samples are not to be heard. Neighbours are joined, so that a cut through several
    /// pieces is one.
    fn refuse(&mut self, skip: Range<u64>) {
        if self.unwanted.len() == self.unwanted.capacity() {
            return;
        }
        let at = self.unwanted.partition_point(|known| known.start < skip.start);
        self.unwanted.insert(at, skip);
        self.unwanted.dedup_by(|later, before| {
            let joined = later.start <= before.end;
            if joined {
                before.end = before.end.max(later.end);
            }
            joined
        });
    }

    /// Fills `room` as far as there is something, and returns how much that was.
    fn read(&mut self, room: &mut [f32], news: &Sender<Sounding>) -> usize {
        let mut filled = 0;
        while filled < room.len() {
            let end = match self.unwanted.first() {
                Some(skip) if self.fading => skip.end,
                Some(skip) if skip.start <= self.next => {
                    self.jump(news);
                    continue;
                }
                Some(skip) => skip.start,
                None => u64::MAX,
            };
            let wanted = usize::try_from(end - self.next).unwrap_or(usize::MAX).min(room.len() - filled);
            let Ok(chunk) = self.samples.read_chunk(wanted.min(self.samples.slots())) else { break };
            if chunk.is_empty() {
                break;
            }
            let (first, second) = chunk.as_slices();
            let place = &mut room[filled..][..chunk.len()];
            place[..first.len()].copy_from_slice(first);
            place[first.len()..].copy_from_slice(second);
            let length = chunk.len();
            chunk.commit_all();
            self.next += length as u64;
            filled += length;
        }
        filled
    }

    /// Throws away what comes next up to the end of the first unwanted piece, unheard and unreported.
    fn jump(&mut self, news: &Sender<Sounding>) {
        self.jump_from(0, news);
    }

    /// The same if so many samples of it have left the ring already.
    fn jump_from(&mut self, taken: u64, news: &Sender<Sounding>) {
        if self.unwanted.is_empty() {
            return;
        }
        let skip = self.unwanted.remove(0);
        let rest = skip.end.saturating_sub(self.next + taken);
        // All of it is there: a piece is only cut together with what has been put in so far.
        if let Ok(chunk) = self.samples.read_chunk(rest as usize) {
            chunk.commit_all();
        }
        self.next = self.next.max(skip.end);
        // What ended just before is said to have ended a moment too early. Otherwise its report would
        // stand in the way of those that are to be dropped.
        self.report(skip.start.saturating_sub(1), news);
        while self.marks.peek().is_ok_and(|mark| mark.at < skip.end) {
            let _ = self.marks.pop();
        }
    }

    fn report(&mut self, heard: u64, news: &Sender<Sounding>) {
        while let Ok(mark) = self.marks.peek().copied() {
            if mark.at > heard {
                break;
            }
            let _ = news.try_send(mark.what);
            let _ = self.marks.pop();
        }
    }
}
