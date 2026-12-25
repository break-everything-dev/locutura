//! Brings the sound of an engine to the rate of the sound card.

use std::f32::consts::PI;

/// Input samples that count for each output sample.
const TAPS: usize = 32;
/// How many of them lie before the place of the output sample.
const BEFORE: usize = TAPS / 2 - 1;

/// Changes the sampling rate by a ratio of whole numbers, with a windowed sinc for each position between
/// two samples that can occur. Works on a stream of pieces of any size.
pub(crate) struct Resampler {
    /// Output samples for `down` input samples.
    up: usize,
    down: usize,
    /// `up` filters of `TAPS` weights each.
    weights: Vec<f32>,
    /// The last `TAPS` input samples, oldest first, followed by what has not been used yet.
    held: Vec<f32>,
    /// Position of the next output sample behind the first held one, in steps of 1/`up`.
    phase: usize,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        let common = greatest_common_divisor(from, to);
        let (up, down) = ((to / common) as usize, (from / common) as usize);
        // Going down, what the lower rate cannot carry has to be filtered out, a little below the limit.
        let cutoff = 0.94 * (to as f32 / from as f32).min(1.0);
        let half = TAPS as f32 / 2.0;
        let mut weights = Vec::with_capacity(up * TAPS);
        for phase in 0..up {
            let between = phase as f32 / up as f32;
            let start = weights.len();
            for tap in 0..TAPS {
                let distance = tap as f32 - BEFORE as f32 - between;
                weights.push(sinc(distance * cutoff) * window(distance / half));
            }
            let sum: f32 = weights[start..].iter().sum();
            weights[start..].iter_mut().for_each(|weight| *weight /= sum);
        }
        Self { up, down, weights, held: vec![0.0; BEFORE], phase: 0 }
    }

    /// Takes a piece and appends what it becomes to `out`.
    pub fn push(&mut self, piece: &[f32], out: &mut Vec<f32>) {
        if self.up == self.down {
            out.extend_from_slice(piece);
            return;
        }
        self.held.extend_from_slice(piece);
        let mut first = self.phase / self.up;
        while first + TAPS <= self.held.len() {
            let weights = &self.weights[self.phase % self.up * TAPS..][..TAPS];
            out.push(weights.iter().zip(&self.held[first..]).map(|(weight, sample)| weight * sample).sum());
            self.phase += self.down;
            first = self.phase / self.up;
        }
        let used = first.min(self.held.len());
        self.held.drain(..used);
        self.phase -= used * self.up;
    }

    /// The end of a stream: hands out what is still held back, and is ready for another one.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        self.push(&[0.0; TAPS - 1 - BEFORE], out);
        self.held.clear();
        self.held.resize(BEFORE, 0.0);
        self.phase = 0;
    }
}

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 { 1.0 } else { (PI * x).sin() / (PI * x) }
}

/// Blackman's window, 0 at -1 and 1.
fn window(x: f32) -> f32 {
    if x.abs() >= 1.0 { 0.0 } else { 0.42 + 0.5 * (PI * x).cos() + 0.08 * (2.0 * PI * x).cos() }
}

fn greatest_common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 { a.max(1) } else { greatest_common_divisor(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f32, rate: u32, samples: usize) -> Vec<f32> {
        (0..samples).map(|n| 0.5 * (2.0 * PI * hertz * n as f32 / rate as f32).sin()).collect()
    }

    fn resampled(from: u32, to: u32, sound: &[f32], piece: usize) -> Vec<f32> {
        let (mut resampler, mut out) = (Resampler::new(from, to), Vec::new());
        sound.chunks(piece).for_each(|chunk| resampler.push(chunk, &mut out));
        resampler.finish(&mut out);
        out
    }

    #[test]
    fn a_tone_stays_the_same_tone_at_another_rate() {
        for (from, to) in [(22_050, 48_000), (24_000, 48_000), (24_000, 44_100), (44_100, 24_000)] {
            let out = resampled(from, to, &tone(440.0, from, from as usize / 2), 700);
            let expected = tone(440.0, to, out.len());
            let middle = out.len() / 10..out.len() * 9 / 10;
            let worst = middle.map(|n| (out[n] - expected[n]).abs()).fold(0.0, f32::max);
            assert!(worst < 0.004, "{from} to {to}: off by {worst}");
            assert!(out.len().abs_diff(to as usize / 2) <= 2, "{from} to {to}: {} samples", out.len());
        }
    }

    #[test]
    fn how_the_sound_is_cut_into_pieces_does_not_matter() {
        let sound = tone(300.0, 22_050, 5_000);
        assert_eq!(resampled(22_050, 48_000, &sound, 5_000), resampled(22_050, 48_000, &sound, 13));
    }

    #[test]
    fn the_same_rate_changes_nothing() {
        let sound = tone(300.0, 48_000, 1_000);
        assert_eq!(resampled(48_000, 48_000, &sound, 77)[..1_000], sound);
    }

    #[test]
    fn what_a_lower_rate_cannot_carry_is_gone() {
        let out = resampled(48_000, 22_050, &tone(15_000.0, 48_000, 24_000), 480);
        assert!(out[200..out.len() - 200].iter().all(|sample| sample.abs() < 0.01));
    }
}
