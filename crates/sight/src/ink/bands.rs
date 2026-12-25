use std::ops::Range;

/// Finds the rows that belong together, from the number of strokes in each. `em` is in rows.
pub(super) fn find(strokes: &[u32], em: f32, bands: &mut Vec<Range<usize>>) {
    /// Closes the gap between an i and its dot.
    const CLOSES: f32 = 0.12;
    /// Lower than any letter: a dash, or the upper edge of a surface, which looks like a stroke at first.
    const LOWEST: f32 = 0.38;
    /// Higher than any line.
    const HIGHEST: f32 = 1.75;

    bands.clear();
    let closes = (CLOSES * em).max(1.0) as usize;
    let mut at = 0;
    while let Some(skipped) = strokes[at..].iter().position(|&count| count > 0) {
        let begin = at + skipped;
        let mut end = begin + 1;
        // Goes on as long as another row with strokes comes soon enough.
        while let Some(gap) = strokes[end..].iter().take(closes).position(|&count| count > 0) {
            end += gap + 1;
        }
        if (end - begin) as f32 > HIGHEST * em {
            split(strokes, begin..end, em, bands);
        } else if (end - begin) as f32 >= LOWEST * em {
            bands.push(begin..end);
        }
        at = end;
    }
}

/// Lines that touch, because they stand close and a g reaches down to an l, are cut where the fewest
/// strokes are.
fn split(strokes: &[u32], rows: Range<usize>, em: f32, bands: &mut Vec<Range<usize>>) {
    /// The distance of lines that stand so close, and the usual height of one alone.
    const DISTANCE: f32 = 1.3;
    const ALONE: f32 = 0.75;
    /// How far from the expected place a cut is looked for.
    const SEARCHED: f32 = 0.35;

    let count = ((rows.len() as f32 / em - ALONE) / DISTANCE).round().max(1.0) + 1.0;
    let distance = rows.len() as f32 / count;
    let mut from = rows.start;
    for line in 1..count as usize {
        let expected = distance.mul_add(line as f32, rows.start as f32);
        let first = ((expected - SEARCHED * em) as usize).max(from + 1);
        let last = ((expected + SEARCHED * em) as usize).min(rows.end - 1);
        let cut = (first..=last).min_by_key(|&row| strokes[row]).unwrap_or(last);
        bands.push(from..cut);
        from = cut;
    }
    bands.push(from..rows.end);
}
