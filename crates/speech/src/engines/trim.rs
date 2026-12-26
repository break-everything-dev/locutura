//! Cuts the silence at both ends of a line, evens out the loudness, and passes the rest on.

use std::ops::ControlFlow;

/// Quieter than this is silence: 40 decibels below the loudest that there can be.
const SILENCE: f32 = 0.01;
/// Speech goes on: after its first loud sample there is another one between these two moments, in seconds.
/// Phonon's decoder clicks faintly when it starts, a tenth of a second before the voice.
const GOES_ON: [f32; 2] = [0.005, 0.035];
/// What is left before the first sound, so that a soft beginning is not cut off, in seconds.
const RUN_UP: f32 = 0.02;
/// What is left after the last sound, for it to die away.
const RUN_OUT: f32 = 0.06;
/// Where the loudness begins to be held back, so that nothing is ever cut off at the top.
const KNEE: f32 = 0.8;

/// Stands between an engine and whoever listens.
pub(super) struct Trim<'a> {
    sound: &'a mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    gain: f32,
    run_up: usize,
    run_out: usize,
    goes_on: [usize; 2],
    has_begun: bool,
    /// How much of the run-out has not come yet.
    owed: usize,
    /// What has been quiet since the last loud sample. It is passed on once something loud follows.
    waiting: Vec<f32>,
}

impl<'a> Trim<'a> {
    pub(super) fn new(
        sample_rate: u32,
        gain: f32,
        sound: &'a mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Self {
        let samples = |seconds: f32| (seconds * sample_rate as f32) as usize;
        Self {
            sound,
            gain,
            run_up: samples(RUN_UP),
            run_out: samples(RUN_OUT),
            goes_on: GOES_ON.map(samples),
            has_begun: false,
            owed: 0,
            waiting: Vec::new(),
        }
    }

    /// Takes the next samples of the engine. Breaks if nobody listens any more.
    pub(super) fn push(&mut self, samples: &[f32]) -> ControlFlow<()> {
        self.waiting.extend(samples.iter().map(|sample| held_back(sample * self.gain)));
        if !self.has_begun {
            let (first, is_speech) = self.beginning();
            self.waiting.drain(..first.saturating_sub(self.run_up));
            self.has_begun = is_speech;
            if !is_speech {
                return ControlFlow::Continue(());
            }
        }
        let wanted = match self.waiting.iter().rposition(|&sample| is_loud(sample)) {
            Some(last) => last + 1 + self.run_out,
            None => self.owed,
        };
        let ready = wanted.min(self.waiting.len());
        self.owed = wanted - ready;
        if ready == 0 {
            return ControlFlow::Continue(());
        }
        let flow = (self.sound)(&self.waiting[..ready]);
        self.waiting.drain(..ready);
        flow
    }
}

impl Trim<'_> {
    /// Where the line may begin, and whether it surely does.
    fn beginning(&self) -> (usize, bool) {
        let [from, to] = self.goes_on;
        let mut place = 0;
        while let Some(next) = self.waiting[place..].iter().position(|&sample| is_loud(sample)) {
            let first = place + next;
            let end = self.waiting.len();
            let after = &self.waiting[(first + from).min(end)..(first + to).min(end)];
            let goes_on = after.iter().any(|&sample| is_loud(sample));
            if goes_on || first + to > end {
                return (first, goes_on);
            }
            place = first + 1;
        }
        (self.waiting.len(), false)
    }
}

fn is_loud(sample: f32) -> bool {
    sample.abs() > SILENCE
}

/// Leaves everything as it is up to the knee and lets the rest come closer and closer to 1.
fn held_back(sample: f32) -> f32 {
    let size = sample.abs();
    if size <= KNEE {
        return sample;
    }
    let above = (size - KNEE) / (1.0 - KNEE);
    (KNEE + (1.0 - KNEE) * above / (1.0 + above)).copysign(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000;

    fn heard(pieces: &[&[f32]], gain: f32) -> Vec<f32> {
        let mut heard = Vec::new();
        let mut sound = |samples: &[f32]| {
            heard.extend_from_slice(samples);
            ControlFlow::Continue(())
        };
        let mut trim = Trim::new(RATE, gain, &mut sound);
        for piece in pieces {
            assert_eq!(trim.push(piece), ControlFlow::Continue(()));
        }
        heard
    }

    #[test]
    fn silence_is_cut_at_both_ends_and_kept_in_the_middle() {
        let (quiet, loud) = ([0.0; 300], [0.5; 100]);
        let all = heard(&[&quiet, &loud, &quiet, &loud, &quiet, &quiet], 1.0);
        let (run_up, run_out) = (20, 60);
        assert_eq!(all.len(), run_up + 100 + 300 + 100 + run_out);
        assert_eq!(all[run_up - 1..=run_up], [0.0, 0.5]);
    }

    #[test]
    fn a_click_is_no_beginning() {
        let mut sound = [0.0; 500];
        sound[10..13].fill(0.015);
        sound[200..].fill(0.5);
        let all = heard(&[&sound[..30], &sound[30..]], 1.0);
        assert_eq!(all.len(), 20 + 300, "it begins just before the voice");
    }

    #[test]
    fn it_does_not_matter_how_the_sound_is_divided() {
        let loud = |at: &usize| *at == 100 || (250..600).contains(at);
        let whole: Vec<f32> = (0..900).map(|at| if loud(&at) { 0.4 } else { 0.001 }).collect();
        let pieces: Vec<&[f32]> = whole.chunks(37).collect();
        assert_eq!(heard(&pieces, 1.0), heard(&[&whole], 1.0));
    }

    #[test]
    fn nothing_is_said_if_nothing_is_heard() {
        assert_eq!(heard(&[&[0.001; 500], &[0.0; 500]], 1.0).len(), 0);
    }

    #[test]
    fn a_voice_that_is_made_louder_never_gets_too_loud() {
        let all = heard(&[&[0.3; 10], &[0.9; 10], &[-0.9; 10]], 2.0);
        assert!((all[0] - 0.6).abs() < 1e-6);
        assert!(all[10] < 1.0 && all[10] > 0.9 && (all[10] + all[20]).abs() < 1e-6);
    }

    #[test]
    fn whoever_stops_listening_is_not_bothered_again() {
        let mut stop = |_: &[f32]| ControlFlow::Break(());
        assert_eq!(Trim::new(RATE, 1.0, &mut stop).push(&[0.5; 10]), ControlFlow::Break(()));
    }
}
