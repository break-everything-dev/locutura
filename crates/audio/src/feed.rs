//! The end of the stream at which the voice puts its sound in.

use std::collections::VecDeque;
use std::ops::{ControlFlow, Range};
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
/// So many pieces can be unwanted before they are begun. Nobody orders that many in advance.
const REFUSED: usize = 64;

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
    skips: Producer<Range<u64>>,
    /// The pieces in the stream that have not been heard to their end, in order.
    places: VecDeque<Place>,
    /// Pieces that were cut before they had begun.
    refused: VecDeque<u64>,
}

/// Where in the stream a piece lies.
struct Place {
    tag: u64,
    samples: Range<u64>,
    /// Whether nothing will be added to it.
    complete: bool,
}

/// The sound of one piece of text.
pub struct Piece<'a> {
    feed: &'a Feed,
    tag: u64,
    shifter: Shifter,
    converted: Vec<f32>,
    begun: bool,
}

impl Feed {
    pub(crate) fn new(
        controls: Arc<Controls>,
        samples: Producer<f32>,
        marks: Producer<Mark>,
        skips: Producer<Range<u64>>,
        rate: u32,
    ) -> Self {
        let inside = Inside { samples, marks, skips, places: VecDeque::new(), refused: VecDeque::new() };
        Self { controls, inside: Arc::new(Mutex::new(inside)), rate }
    }

    /// The pace, the volume, and whether there is a pause.
    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// Begins a piece whose sound comes with `rate` samples a second. `tag` comes back when it is heard,
    /// and no two pieces may have the same. `shift` moves the voice up or down by that many semitones,
    /// and does not change how long it takes.
    pub fn begin(&self, tag: u64, rate: u32, shift: f32) -> Piece<'_> {
        let mut inside = self.inside();
        let read = self.controls.read.load(Relaxed);
        inside.places.retain(|place| !place.complete || place.samples.end > read);
        if let Some(refused) = inside.refused.iter().position(|&refused| refused == tag) {
            inside.refused.remove(refused);
        } else {
            let here = self.controls.written.load(Relaxed);
            inside.places.push_back(Place { tag, samples: here..here, complete: false });
        }
        let shifter = Shifter::new(rate, self.rate, shift);
        Piece { feed: self, tag, shifter, converted: Vec::new(), begun: false }
    }

    /// Takes a piece out of the stream, whether it is being heard, waiting, being made or yet to begin.
    /// What is being heard fades out. All others stay.
    pub fn cut(&self, tag: u64) {
        let mut inside = self.inside();
        let Some(place) = inside.places.iter().position(|place| place.tag == tag) else {
            if inside.refused.len() == REFUSED {
                inside.refused.pop_front();
            }
            return inside.refused.push_back(tag);
        };
        if let Some(place) = inside.places.remove(place)
            && !place.samples.is_empty()
        {
            // There is room: the mixer takes them out a hundred times a second.
            let _ = inside.skips.push(place.samples);
        }
    }

    /// The piece that is being heard, and how much of it has been, at the pace at which it was made.
    pub fn heard(&self) -> Option<(u64, Duration)> {
        let read = self.controls.read.load(Relaxed);
        let inside = self.inside();
        let place = inside.places.iter().find(|place| place.samples.contains(&read))?;
        let samples = read - place.samples.start;
        Some((place.tag, Duration::from_secs_f64(samples as f64 / f64::from(self.rate))))
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        // Nothing in there can be left half done by a panic.
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts samples into the stream, and waits if it is full. Breaks if the piece was cut, or if there is no
    /// sound card any more at the other end.
    fn put(&self, tag: u64, mut samples: &[f32], mut before: Option<Sounding>) -> ControlFlow<()> {
        loop {
            {
                let mut inside = self.inside();
                let Inside { places, samples: stream, marks, .. } = &mut *inside;
                let Some(place) = places.iter_mut().find(|place| place.tag == tag) else {
                    return ControlFlow::Break(());
                };
                if stream.is_abandoned() {
                    return ControlFlow::Break(());
                }
                let here = self.controls.written.load(Relaxed);
                if let Some(what) = before.take() {
                    // If there is no room, hundreds of pieces are waiting; one report less does no harm.
                    let _ = marks.push(Mark { at: here, what });
                }
                if place.samples.is_empty() {
                    place.samples.start = here;
                }
                let length = samples.len().min(stream.slots());
                for sample in &samples[..length] {
                    let _ = stream.push(*sample);
                }
                place.samples.end = here + length as u64;
                self.controls.written.store(place.samples.end, Relaxed);
                samples = &samples[length..];
                if samples.is_empty() {
                    return ControlFlow::Continue(());
                }
            }
            thread::sleep(PATIENCE);
        }
    }

    fn complete(&self, tag: u64) {
        if let Some(place) = self.inside().places.iter_mut().find(|place| place.tag == tag) {
            place.complete = true;
        }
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
        // Even without sound: that is how an engine learns early that nobody listens.
        let started = (!self.converted.is_empty() && !std::mem::replace(&mut self.begun, true))
            .then_some(Sounding::Started(self.tag));
        if started.is_some() && ended.is_some() {
            // Nothing was ever said. Both are reported all the same, so that nobody waits for ever.
            self.feed.put(self.tag, &[], started)?;
            return self.feed.put(self.tag, &self.converted, ended);
        }
        self.feed.put(self.tag, &self.converted, started.or(ended))
    }
}

/// An engine that gave up in the middle leaves a piece that nobody would ever hear the end of.
impl Drop for Piece<'_> {
    fn drop(&mut self) {
        self.feed.complete(self.tag);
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

    /// Seconds in which there is something to be heard.
    fn sounding(sound: &[f32]) -> f32 {
        sound.chunks(480).filter(|part| loudest(part) > 0.05).count() as f32 / 100.0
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
        feed.cut(1);
        feed.cut(2);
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
        feed.cut(1);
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
        feed.cut(1);
        assert!(piece.push(&hum(0.1)).is_break());
    }

    #[test]
    fn a_loudspeaker_that_has_gone_keeps_nobody_waiting() {
        let (feed, mixer, _news) = stream();
        let mut piece = feed.begin(1, RATE, 0.0);
        assert!(piece.push(&hum(1.0)).is_continue());
        drop(mixer);
        // More than there is room for: without anybody to take it out, this would wait for ever.
        assert!(piece.push(&hum(60.0)).is_break());
    }

    #[test]
    fn a_piece_can_be_unwanted_before_it_has_begun() {
        let (feed, _mixer, _news) = stream();
        feed.cut(7);
        assert!(feed.begin(7, RATE, 0.0).push(&hum(0.1)).is_break());
        assert!(feed.begin(8, RATE, 0.0).push(&hum(0.1)).is_continue());
    }

    #[test]
    fn whoever_is_heard_goes_on_when_a_later_piece_is_cut() {
        for pace in [1.0, 1.4] {
            let (feed, mut mixer, news) = stream();
            feed.controls().set_pace(pace);
            for tag in 1..=4 {
                say(&feed, tag, 0.5);
            }
            // So late that the beginning of the second piece has been looked at already.
            hear(&mut mixer, 0.55 / pace);
            feed.cut(2);
            feed.cut(3);
            let heard = hear(&mut mixer, 1.0);
            assert!((0.45..0.55).contains(&(pace * sounding(&heard))), "{} s", sounding(&heard));
            assert_eq!(
                news.try_iter().collect::<Vec<_>>(),
                [Sounding::Started(1), Sounding::Ended(1), Sounding::Started(4), Sounding::Ended(4)]
            );
        }
    }

    #[test]
    fn what_waits_behind_a_piece_that_is_cut_comes_at_once() {
        let (feed, mut mixer, news) = stream();
        say(&feed, 1, 2.0);
        say(&feed, 2, 0.5);
        hear(&mut mixer, 0.3);
        feed.cut(1);
        let heard = hear(&mut mixer, 0.7);
        assert!(loudest(&heard[4_800..5_280]) > 0.4, "it has begun after a tenth of a second");
        assert_eq!(
            news.try_iter().collect::<Vec<_>>(),
            [Sounding::Started(1), Sounding::Started(2), Sounding::Ended(2)]
        );
    }

    #[test]
    fn how_far_a_piece_is_can_be_asked() {
        let (feed, mut mixer, _news) = stream();
        say(&feed, 1, 0.5);
        say(&feed, 2, 0.5);
        hear(&mut mixer, 0.3);
        let (tag, so_far) = feed.heard().unwrap();
        assert_eq!(tag, 1);
        assert!((0.28..0.32).contains(&so_far.as_secs_f32()), "{so_far:?}");
        hear(&mut mixer, 0.4);
        assert_eq!(feed.heard().map(|(tag, _)| tag), Some(2));
        feed.cut(2);
        hear(&mut mixer, 0.1);
        assert_eq!(feed.heard(), None);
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
