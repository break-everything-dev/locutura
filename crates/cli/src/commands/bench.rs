//! Measuring.

use std::io::{self, Write as _};
use std::time::Duration;

use locutura_reader::{BenchOptions, Report};

use super::{Done, print_json, say};
use crate::arguments::Bench;
use crate::show;

/// Measures, and prints what came of it.
pub fn bench(options: Bench, json: bool) -> Done {
    let Bench { engine, light, auto, moving } = options;
    let options = BenchOptions { engine, light, auto: auto.map(Duration::from_millis), moving };
    let _ = writeln!(io::stderr(), "A made-up game is played. This takes two to four minutes.");
    let report = locutura_reader::bench(&options).map_err(|error| error.to_string())?;
    if json { print_json(&report) } else { say(&text(&report)) }
}

fn text(report: &Report) -> String {
    let Report {
        engine,
        delay_ms,
        delays,
        words,
        missed,
        wrong,
        extra,
        wrong_voices,
        busy,
        idle,
        empty,
        memory,
    } = report;
    let delay = delay_ms.map_or_else(
        || "nothing was said into silence".to_owned(),
        |[middle, most]| format!("{middle} ms, nine of ten below {most} ms ({delays} clauses)"),
    );
    let percent = |part: f64| format!("{:.1} % of one core", part * 100.0);
    format!(
        "Engine            {engine}\n\
         From the last letter of a clause to its first sound: {delay}\n\
         Of {words} words    {missed} missed, {wrong} wrong, {extra} too many\n\
         Wrong voices      {wrong_voices}\n\
         While it plays    {}\n\
         While it rests    {}\n\
         Without any text  {}\n\
         Memory            {}",
        percent(*busy),
        percent(*idle),
        percent(*empty),
        show::size(*memory)
    )
}
