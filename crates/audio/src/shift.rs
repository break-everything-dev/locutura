//! Brings the sound of an engine to the rate of the sound card, and a voice a little higher or lower.

use crate::resample::Resampler;
use crate::stretch::Stretch;

/// Rates are rounded to this many hertz. That is far less than an ear can tell, and it keeps the number
/// of filters in the resampler small.
const ROUND: f32 = 100.0;

/// A voice that is played faster is higher, but also shorter. So it is given its length back afterwards.
/// Whoever is higher also sounds smaller, which is wanted: that is how a woman's voice becomes a child's.
pub(crate) struct Shifter {
    resampler: Resampler,
    back: Option<Back>,
}

/// What gives a voice its length back.
struct Back {
    pace: f32,
    stretch: Stretch,
    waiting: Vec<f32>,
    block: Vec<f32>,
}

impl Shifter {
    pub fn new(from: u32, to: u32, semitones: f32) -> Self {
        let wanted = from as f32 * (semitones / 12.0).exp2();
        let shifted = ((wanted / ROUND).round() * ROUND) as u32;
        if semitones == 0.0 || shifted == from {
            return Self { resampler: Resampler::new(from, to), back: None };
        }
        let stretch = Stretch::new(to);
        let back = Back {
            pace: from as f32 / shifted as f32,
            block: vec![0.0; stretch.block()],
            stretch,
            waiting: Vec::new(),
        };
        Self { resampler: Resampler::new(shifted, to), back: Some(back) }
    }

    /// Takes a piece and appends what it becomes to `out`.
    pub fn push(&mut self, piece: &[f32], out: &mut Vec<f32>) {
        let Some(back) = &mut self.back else { return self.resampler.push(piece, out) };
        self.resampler.push(piece, &mut back.waiting);
        back.pass_on(out);
    }

    /// The end of a stream: hands out what is still held back.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        let Some(back) = &mut self.back else { return self.resampler.finish(out) };
        self.resampler.finish(&mut back.waiting);
        // Silence behind it, so that all of the voice comes out.
        back.waiting.resize(back.waiting.len() + 4 * back.block.len(), 0.0);
        back.pass_on(out);
    }
}

impl Back {
    fn pass_on(&mut self, out: &mut Vec<f32>) {
        let mut used = 0;
        while self.stretch.missing() <= self.waiting.len() - used {
            let more = |room: &mut [f32]| {
                let rest = &self.waiting[used..];
                let length = room.len().min(rest.len());
                room[..length].copy_from_slice(&rest[..length]);
                used += length;
                length
            };
            self.stretch.next(self.pace, more, &mut self.block);
            out.extend_from_slice(&self.block);
        }
        self.waiting.drain(..used);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hum(hertz: f32, rate: u32, seconds: f32) -> Vec<f32> {
        (0..(seconds * rate as f32) as usize)
            .map(|n| 0.4 * (std::f32::consts::TAU * hertz * n as f32 / rate as f32).sin())
            .collect()
    }

    fn swings(sound: &[f32]) -> usize {
        sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
    }

    #[test]
    fn a_shifted_voice_is_higher_or_lower_and_takes_as_long() {
        for semitones in [-3.0, 0.0, 2.0, 4.0_f32] {
            let (mut shifter, mut out) = (Shifter::new(24_000, 48_000, semitones), Vec::new());
            for piece in hum(200.0, 24_000, 1.0).chunks(1_920) {
                shifter.push(piece, &mut out);
            }
            shifter.finish(&mut out);
            assert!(out.len().abs_diff(48_000) < 3_000, "{semitones}: {} samples", out.len());
            let pitch = swings(&out[12_000..36_000]) as f32 * 2.0;
            let wanted = 200.0 * (semitones / 12.0).exp2();
            assert!((pitch - wanted).abs() < 5.0, "{semitones}: {pitch} Hz instead of {wanted}");
        }
    }
}
