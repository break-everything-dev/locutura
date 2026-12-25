//! The end of the stream at which the voice puts its sound in.

use std::ops::ControlFlow;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rtrb::Producer;

use crate::mixer::{Controls, Mark, Sounding};
use crate::shift::Shifter;

/// How long the voice sleeps when more than enough is ready.
const PATIENCE: Duration = Duration::from_millis(15);
/// The silence after each piece, at least: the pace changer looks this far ahead.
const REST: Duration = Duration::from_millis(80);

/// Takes in the sound of one piece of text after the other. Cheap to clone: the thread that makes the
/// sound has one, and whoever decides that nobody wants to hear it any more has another.
#[derive(Clone)]
pub struct Feed {
    controls: Arc<Controls>,
    inside: Arc<Mutex<Inside>>,
    rate: u32,
}

struct Inside {
    samples: Producer<f32>,
    marks: Producer<Mark>,
    /// Goes up with each cut. Sound that was begun before the last one is refused.
    cuts: u64,
}

/// The sound of one piece of text.
pub struct Piece<'a> {
    feed: &'a Feed,
    tag: u64,
    cuts: u64,
    shifter: Shifter,
    converted: Vec<f32>,
    begun: bool,
}

impl Feed {
    pub(crate) fn new(
        controls: Arc<Controls>,
        samples: Producer<f32>,
        marks: Producer<Mark>,
        rate: u32,
    ) -> Self {
        Self { controls, inside: Arc::new(Mutex::new(Inside { samples, marks, cuts: 0 })), rate }
    }

    /// The pace, the volume, and whether there is a pause.
    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// Begins a piece whose sound comes with `rate` samples a second. `tag` comes back when it is heard.
    /// `shift` moves the voice up or down by that many semitones, and does not change how long it takes.
    pub fn begin(&self, tag: u64, rate: u32, shift: f32) -> Piece<'_> {
        let cuts = self.inside().cuts;
        let shifter = Shifter::new(rate, self.rate, shift);
        Piece { feed: self, tag, cuts, shifter, converted: Vec::new(), begun: false }
    }

    /// Fades out what is being heard and forgets everything that is waiting, including the pieces that
    /// have been begun and are still being made.
    pub fn cut(&self) {
        let mut inside = self.inside();
        inside.cuts += 1;
        self.controls.cut.store(self.controls.written.load(Relaxed), Relaxed);
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        // Nothing in there can be left half done by a panic.
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts samples into the stream, and waits if it is full. Breaks if there was a cut.
    fn put(&self, cuts: u64, mut samples: &[f32], mut before: Option<Sounding>) -> ControlFlow<()> {
        loop {
            {
                let mut inside = self.inside();
                if inside.cuts != cuts {
                    return ControlFlow::Break(());
                }
                if let Some(what) = before.take() {
                    self.mark(&mut inside, what);
                }
                let length = samples.len().min(inside.samples.slots());
                for sample in &samples[..length] {
                    let _ = inside.samples.push(*sample);
                }
                self.controls.written.fetch_add(length as u64, Relaxed);
                samples = &samples[length..];
            }
            if samples.is_empty() {
                return ControlFlow::Continue(());
            }
            thread::sleep(PATIENCE);
        }
    }

    fn mark(&self, inside: &mut Inside, what: Sounding) {
        // If there is no room, hundreds of pieces are waiting; one report less does no harm.
        let _ = inside.marks.push(Mark { at: self.controls.written.load(Relaxed), what });
    }
}

impl Piece<'_> {
    /// Adds sound. Breaks if nobody wants to hear the piece any more.
    pub fn push(&mut self, sound: &[f32]) -> ControlFlow<()> {
        self.converted.clear();
        self.shifter.push(sound, &mut self.converted);
        self.pass_on(None)
    }

    /// The piece is complete. `pause` is the silence until the next one.
    pub fn finish(mut self, pause: Duration) -> ControlFlow<()> {
        self.converted.clear();
        self.shifter.finish(&mut self.converted);
        self.pass_on(None)?;
        let silence = pause.max(REST).as_secs_f32() * self.feed.rate as f32;
        self.converted.clear();
        self.converted.resize(silence as usize, 0.0);
        self.pass_on(Some(Sounding::Ended(self.tag)))
    }

    fn pass_on(&mut self, ended: Option<Sounding>) -> ControlFlow<()> {
        if self.converted.is_empty() {
            return ControlFlow::Continue(());
        }
        let started = (!std::mem::replace(&mut self.begun, true)).then_some(Sounding::Started(self.tag));
        if started.is_some() && ended.is_some() {
            // Nothing was ever said. Both are reported all the same, so that nobody waits for ever.
            self.feed.put(self.cuts, &[], started)?;
            return self.feed.put(self.cuts, &self.converted, ended);
        }
        self.feed.put(self.cuts, &self.converted, started.or(ended))
    }
}

#[cfg(test)]
mod tests {
    use crossbeam_channel::{Receiver, bounded};

    use super::*;
    use crate::mixer::{Mixer, mixer};

    const RATE: u32 = 48_000;

    fn stream() -> (Feed, Mixer, Receiver<Sounding>) {
        let (news_in, news) = bounded(64);
        let (feed, mixer) = mixer(RATE, news_in);
        (feed, mixer, news)
    }

    fn hum(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|n| (n as f32 * 0.02).sin() * 0.5).collect()
    }

    /// What the sound card would hear in that time, taken in pieces of 10 ms.
    fn hear(mixer: &mut Mixer, seconds: f32) -> Vec<f32> {
        let mut heard = vec![0.0; (seconds * RATE as f32) as usize];
        heard.chunks_mut(480).for_each(|chunk| mixer.fill(chunk));
        heard
    }

    fn say(feed: &Feed, tag: u64, seconds: f32) {
        let mut piece = feed.begin(tag, RATE, 0.0);
        assert!(piece.push(&hum(seconds)).is_continue());
        assert!(piece.finish(Duration::from_millis(100)).is_continue());
    }

    fn loudest(sound: &[f32]) -> f32 {
        sound.iter().fold(0.0, |loudest, sample| sample.abs().max(loudest))
    }

    #[test]
    fn pieces_are_reported_when_they_are_heard() {
        let (feed, mut mixer, news) = stream();
        say(&feed, 1, 0.5);
        say(&feed, 2, 0.5);
        hear(&mut mixer, 0.4);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Sounding::Started(1)]);
        hear(&mut mixer, 0.15);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Sounding::Ended(1)]);
        hear(&mut mixer, 0.7);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Sounding::Started(2), Sounding::Ended(2)]);
    }

    #[test]
    fn a_cut_is_silent_within_fifty_milliseconds_and_does_not_click() {
        let (feed, mut mixer, news) = stream();
        say(&feed, 1, 2.0);
        say(&feed, 2, 2.0);
        let before = hear(&mut mixer, 0.3);
        feed.cut();
        let after = hear(&mut mixer, 0.5);
        assert!(loudest(&before) > 0.4);
        assert_eq!(loudest(&after[2_400..]), 0.0);
        let steepest = after.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(steepest < 0.02, "a jump of {steepest}");
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Sounding::Started(1)]);
    }

    #[test]
    fn what_comes_after_a_cut_is_heard_from_its_beginning() {
        let (feed, mut mixer, news) = stream();
        say(&feed, 1, 2.0);
        hear(&mut mixer, 0.2);
        feed.cut();
        say(&feed, 2, 0.5);
        let heard = hear(&mut mixer, 0.8);
        assert!(loudest(&heard[4_800..]) > 0.4);
        assert_eq!(
            news.try_iter().collect::<Vec<_>>(),
            [Sounding::Started(1), Sounding::Started(2), Sounding::Ended(2)]
        );
    }

    #[test]
    fn a_voice_that_is_still_speaking_learns_that_it_was_cut() {
        let (feed, _mixer, _news) = stream();
        let mut piece = feed.begin(1, RATE, 0.0);
        assert!(piece.push(&hum(0.1)).is_continue());
        feed.cut();
        assert!(piece.push(&hum(0.1)).is_break());
    }

    #[test]
    fn a_pause_loses_nothing() {
        let (feed, mut mixer, _news) = stream();
        say(&feed, 1, 1.0);
        hear(&mut mixer, 0.2);
        feed.controls().set_paused(true);
        hear(&mut mixer, 0.1);
        let waiting = feed.controls().waiting();
        assert_eq!(loudest(&hear(&mut mixer, 1.0)), 0.0);
        assert!((feed.controls().waiting() - waiting).abs() < 1e-3);
        feed.controls().set_paused(false);
        assert!(loudest(&hear(&mut mixer, 0.3)) > 0.4);
    }

    #[test]
    fn pace_and_volume_count_at_once() {
        let (feed, mut mixer, _news) = stream();
        say(&feed, 1, 4.0);
        hear(&mut mixer, 0.5);
        let waiting = feed.controls().waiting();
        feed.controls().set_pace(2.0);
        feed.controls().set_volume(0.25);
        let heard = hear(&mut mixer, 1.0);
        assert!((waiting - feed.controls().waiting() - 2.0).abs() < 0.05);
        assert!((loudest(&heard[4_800..]) - 0.125).abs() < 0.01);
    }

    #[test]
    fn a_volume_of_nothing_is_no_pause() {
        let (feed, mut mixer, news) = stream();
        feed.controls().set_volume(0.0);
        say(&feed, 1, 0.2);
        assert_eq!(loudest(&hear(&mut mixer, 0.4)), 0.0);
        assert_eq!(news.try_iter().last(), Some(Sounding::Ended(1)));
    }

    #[test]
    fn a_piece_without_sound_is_reported_all_the_same() {
        let (feed, mut mixer, news) = stream();
        assert!(feed.begin(9, RATE, 0.0).finish(Duration::ZERO).is_continue());
        hear(&mut mixer, 0.2);
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [Sounding::Started(9), Sounding::Ended(9)]);
    }
}
