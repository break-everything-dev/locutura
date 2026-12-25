//! Divides a text into the pieces that Phonon was taught with (a unigram model of `SentencePiece`).

use std::{collections::HashMap, path::Path};

use serde::Deserialize;

/// Stands for a space, and before every text.
const SPACE: char = '\u{2581}';

pub(super) struct Tokenizer {
    pieces: HashMap<String, (i64, f32)>,
    longest: usize,
    /// Signs that are in no piece are written as bytes.
    bytes: Vec<i64>,
    unlikely: f32,
}

#[derive(Deserialize)]
struct File {
    model: Model,
}

#[derive(Deserialize)]
struct Model {
    vocab: Vec<(String, f32)>,
}

impl Tokenizer {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        let file: File = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        Self::of(file.model.vocab)
    }

    fn of(vocabulary: Vec<(String, f32)>) -> Result<Self, String> {
        let unlikely = vocabulary.iter().map(|(_, score)| *score).fold(0.0, f32::min) - 10.0;
        let pieces: HashMap<_, _> =
            (0..).zip(vocabulary).map(|(number, (piece, score))| (piece, (number, score))).collect();
        let byte = |byte: u8| pieces.get(&format!("<0x{byte:02X}>")).map(|(number, _)| *number);
        let bytes = (0..=u8::MAX).map(byte).collect::<Option<_>>().ok_or("It has no pieces for bytes.")?;
        let longest = pieces.keys().map(|piece| piece.chars().count()).max().unwrap_or(0);
        Ok(Self { pieces, longest, bytes, unlikely })
    }

    /// The numbers of the likeliest pieces that make up the text.
    pub(super) fn numbers(&self, text: &str) -> Vec<i64> {
        let signs: Vec<char> = [SPACE]
            .into_iter()
            .chain(text.chars().map(|sign| if sign == ' ' { SPACE } else { sign }))
            .collect();
        // The best way to each place: how likely it is, and the piece it ends with.
        let mut best: Vec<(f32, usize, Option<i64>)> = vec![(f32::NEG_INFINITY, 0, None); signs.len() + 1];
        best[0].0 = 0.0;
        for from in 0..signs.len() {
            let mut piece = String::new();
            for to in from + 1..=(from + self.longest).min(signs.len()) {
                piece.push(signs[to - 1]);
                let known = self.pieces.get(&piece).map(|&(number, score)| (Some(number), score));
                let Some((number, score)) = known.or((to == from + 1).then_some((None, self.unlikely)))
                else {
                    continue;
                };
                let likely = best[from].0 + score;
                if likely > best[to].0 {
                    best[to] = (likely, from, number);
                }
            }
        }
        let (mut numbers, mut to) = (Vec::new(), signs.len());
        while to > 0 {
            let (_, from, number) = best[to];
            if let Some(number) = number {
                numbers.push(number);
            } else {
                let mut buffer = [0; 4];
                let bytes = signs[from].encode_utf8(&mut buffer).bytes().rev();
                numbers.extend(bytes.map(|byte| self.bytes[usize::from(byte)]));
            }
            to = from;
        }
        numbers.reverse();
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenizer(pieces: &[(&str, f32)]) -> Tokenizer {
        let bytes = (0..=u8::MAX).map(|byte| (format!("<0x{byte:02X}>"), 0.0));
        let pieces = pieces.iter().map(|&(piece, score)| (piece.to_owned(), score));
        Tokenizer::of(bytes.chain(pieces).collect()).unwrap()
    }

    #[test]
    fn the_likeliest_pieces_win_over_the_longest() {
        let tokenizer = tokenizer(&[("▁he", -3.0), ("▁hel", -9.0), ("llo", -3.0), ("lo", -2.0), ("▁", -4.0)]);
        assert_eq!(tokenizer.numbers("hello"), [256, 258]);
    }

    #[test]
    fn signs_that_nobody_knows_become_bytes() {
        let tokenizer = tokenizer(&[("▁", -1.0), ("a", -1.0)]);
        assert_eq!(tokenizer.numbers("aé"), [256, 257, 0xc3, 0xa9]);
        assert_eq!(tokenizer.numbers(""), [256]);
    }
}
