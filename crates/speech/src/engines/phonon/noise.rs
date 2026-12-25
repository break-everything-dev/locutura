//! Chance that is always the same: whoever hears a line again hears it as it was.

use std::f32::consts::TAU;

/// Random numbers around zero.
pub(super) struct Noise {
    state: u64,
}

impl Noise {
    /// The same voice and the same text give the same noise.
    pub(super) fn of(voice: &str, text: &str) -> Self {
        // FNV-1a.
        let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        let bytes = voice.bytes().chain([0]).chain(text.bytes());
        Self { state: bytes.fold(0xcbf2_9ce4_8422_2325, mix) }
    }

    /// Fills a row with numbers whose spread is `spread` (the normal distribution, by Box and Muller).
    pub(super) fn fill(&mut self, row: &mut [f32], spread: f32) {
        for pair in row.chunks_mut(2) {
            let (radius, angle) = ((-2.0 * (1.0 - self.next()).ln()).sqrt() * spread, self.next() * TAU);
            for (number, wave) in pair.iter_mut().zip([angle.cos(), angle.sin()]) {
                *number = radius * wave;
            }
        }
    }

    /// From 0 to just below 1 (`SplitMix64`).
    fn next(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(voice: &str, text: &str) -> Vec<f32> {
        let mut row = vec![0.0; 4000];
        Noise::of(voice, text).fill(&mut row, 0.5);
        row
    }

    #[test]
    fn the_same_line_gives_the_same_noise() {
        assert_eq!(row("ada", "Hello."), row("ada", "Hello."));
        assert_ne!(row("ada", "Hello."), row("bo", "Hello."));
        assert_ne!(row("ab", "c"), row("a", "bc"));
    }

    #[test]
    fn the_numbers_are_spread_as_they_should_be() {
        let row = row("ada", "Hello.");
        let middle = row.iter().sum::<f32>() / 4000.0;
        let spread = (row.iter().map(|number| number * number).sum::<f32>() / 4000.0).sqrt();
        assert!(middle.abs() < 0.03 && (spread - 0.5).abs() < 0.03, "{middle} {spread}");
        assert!(row.iter().all(|number| number.is_finite()));
    }
}
