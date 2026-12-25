//! Whether every word of a game is said once, in order, and soon.

mod typist;

use locutura_core::{Follower, Happening, Look, Moment, PassageId, SeenLine};
use proptest::prelude::*;
use typist::{Eyes, Game, Page, Verdict, bare_words, compare, delays, follow, scripts, spoken, written};

/// Slow, usual, fast and immediate, with and without pauses, fading, a marker and an empty box.
fn games() -> Vec<Game> {
    let game = Game::default();
    vec![
        Game { letters_a_second: Some(12.0), ..game },
        Game { letters_a_second: Some(25.0), pause: 120.0, marker: Some("▼"), ..game },
        Game { letters_a_second: Some(40.0), fade: 80.0, marker: Some(" »"), gap: 150.0, ..game },
        Game { letters_a_second: Some(60.0), pause: 50.0, marker: Some(" v"), width: 28, ..game },
        Game { letters_a_second: Some(150.0), hold: 800.0, gap: 500.0, ..game },
        Game { letters_a_second: None, marker: Some("\n."), hold: 1000.0, ..game },
    ]
}

#[test]
fn everything_is_said_once_and_in_order() {
    for game in games() {
        for (name, pages) in scripts::all() {
            for looks_a_second in [10.0, 17.0, 30.0] {
                let looks =
                    game.perform(&pages).looks(Eyes { looks_a_second, irregular: 0.5, ..Eyes::PERFECT }, 1);
                let verdict = compare(&written(&pages), &spoken(&follow(&looks)));
                assert!(verdict.is_perfect(), "{name}, {game:?}, {looks_a_second} looks: {verdict:?}");
            }
        }
    }
}

#[test]
fn hardly_a_word_suffers_from_misread_words_and_lost_lines() {
    let mut verdict = Verdict::default();
    for game in games() {
        for (name, pages) in scripts::all() {
            let performance = game.perform(&pages);
            for seed in 0..12 {
                let one = compare(&written(&pages), &spoken(&follow(&performance.looks(Eyes::TIRED, seed))));
                if !one.is_complete() {
                    println!("{name} {seed} {game:?}: lost {:?}, twice {:?}", one.lost, one.added);
                }
                verdict.include(one);
            }
        }
    }
    // Three in a hundred words are misread in every look, and one line in two hundred is lost.
    let wrong = verdict.lost.len() + verdict.added.len();
    println!("{} words, {wrong} lost or said twice, {} misread", verdict.words, verdict.misread.len());
    assert!(wrong * 1000 <= verdict.words, "{:?} {:?}", verdict.lost, verdict.added);
    assert!(verdict.misread.len() * 1000 <= verdict.words, "{:?}", verdict.misread);
}

#[test]
fn a_clause_is_handed_out_at_the_first_or_second_look() {
    let game = Game { marker: Some("▼"), ..Game::default() };
    let mut all = Vec::new();
    for (_, pages) in scripts::all() {
        let performance = game.perform(&pages);
        let looks = performance.looks(Eyes::PERFECT, 1);
        all.extend(delays(&performance, &looks, &follow(&looks)));
    }
    let soon = all.iter().filter(|(looks, _)| *looks <= 2).count();
    assert!(soon * 10 >= all.len() * 8, "{soon} of {}: {all:?}", all.len());
}

#[test]
fn a_box_that_scrolls_says_every_line_once() {
    // Four lines fit. Each page is added below, and the oldest lines leave.
    let pages: Vec<_> =
        scripts::harbour().into_iter().map(|page| Page { name: None, added: true, ..page }).collect();
    for letters_a_second in [Some(30.0), Some(80.0), None] {
        let game = Game { letters_a_second, lines: 4, ..Game::default() };
        let verdict =
            compare(&written(&pages), &spoken(&follow(&game.perform(&pages).looks(Eyes::PERFECT, 1))));
        assert!(verdict.is_perfect(), "{letters_a_second:?}: {verdict:?}");
    }
}

#[test]
fn nothing_has_to_be_read_again_while_the_picture_stands_still() {
    let pages = scripts::harbour();
    let looks = Game { hold: 2000.0, ..Game::default() }.perform(&pages).looks(Eyes::PERFECT, 1);
    let mut follower = Follower::default();
    let (mut said, mut read) = (String::new(), 0);
    let mut take = |news: Vec<Happening>| {
        for happening in news {
            if let Happening::Clause { text, .. } = happening {
                said = format!("{said} {text}");
            }
        }
    };
    for look in &looks {
        if look.still {
            if follower.due().is_some_and(|due| due <= look.at) {
                take(follower.unchanged(look.at));
            }
        } else {
            read += 1;
            take(follower.look(look));
        }
    }
    let verdict = compare(&written(&pages), &said);
    assert!(verdict.is_perfect(), "{verdict:?}");
    assert!(read * 2 < looks.len(), "{read} of {} pictures were read", looks.len());
}

/// Lets a follower see whole lines at the given times, in milliseconds.
fn see(looks: &[(u64, &str, &[&str])]) -> Vec<Happening> {
    let mut follower = Follower::default();
    let look = |&(at, name, lines): &(u64, &str, &[&str])| Look {
        at: Moment::from_millis(at),
        name: (!name.is_empty()).then(|| name.to_owned()),
        lines: lines.iter().map(|line| SeenLine::of(line)).collect(),
        ..Look::default()
    };
    looks.iter().flat_map(|each| follower.look(&look(each))).collect()
}

fn clauses(happenings: &[Happening]) -> Vec<(u64, &str)> {
    happenings
        .iter()
        .filter_map(|happening| match happening {
            Happening::Clause { passage, text, .. } => Some((passage.0, text.as_str())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_box_that_blinks_still_shows_the_same_passage() {
    let line = "The rain had stopped.";
    let news = see(&[
        (0, "", &[line]),
        (50, "", &[line]),
        (100, "", &[]),
        (250, "", &[]),
        (300, "", &[line]),
        (900, "", &[line]),
    ]);
    assert_eq!(clauses(&news), [(1, line)]);
    assert!(!news.iter().any(|happening| matches!(happening, Happening::Gone { .. })));
}

#[test]
fn a_box_that_stays_empty_has_lost_its_passage() {
    let news = see(&[(0, "", &["Go."]), (50, "", &["Go."]), (100, "", &[]), (440, "", &[]), (460, "", &[])]);
    assert_eq!(news.last(), Some(&Happening::Gone { passage: PassageId(1) }));
}

#[test]
fn the_next_line_may_begin_like_the_last_one_or_be_the_same() {
    let news = see(&[
        (0, "", &["I know."]),
        (50, "", &["I know."]),
        (800, "", &["I know."]),
        (850, "", &["I"]),
        (900, "", &["I know"]),
        (950, "", &["I know."]),
        (1000, "", &["I know."]),
        (1800, "", &["I know."]),
        (1850, "", &["I know what you mean."]),
        (1900, "", &["I know what you mean."]),
    ]);
    assert_eq!(clauses(&news), [(1, "I know."), (2, "I know."), (3, "I know what you mean.")]);
}

#[test]
fn the_same_words_from_somebody_else_are_said_again() {
    let news = see(&[
        (0, "Ada", &["What?"]),
        (50, "Ada", &["What?"]),
        (900, "Ada", &["What?"]),
        (950, "Ben", &["What?"]),
        (1000, "Ben", &["What?"]),
        (1050, "Ben", &["What?"]),
    ]);
    assert_eq!(clauses(&news), [(1, "What?"), (2, "What?")]);
    assert!(news.contains(&Happening::Began { passage: PassageId(2), name: Some("Ben".into()) }));
}

#[test]
fn another_name_below_the_same_text_says_only_what_is_new() {
    let news = see(&[
        (0, "Ada", &["Is it you?"]),
        (50, "Ada", &["Is it you?"]),
        (900, "Ada", &["Is it you?"]),
        (950, "Ben", &["Is it you?", "Who else?"]),
        (1000, "Ben", &["Is it you?", "Who else?"]),
        (1050, "Ben", &["Is it you?", "Who else?"]),
    ]);
    assert_eq!(clauses(&news), [(1, "Is it you?"), (2, "Who else?")]);
}

#[test]
fn a_name_that_was_misread_once_is_corrected() {
    let news =
        see(&[(0, "Aba", &["Good"]), (50, "Ada", &["Good morning"]), (100, "Ada", &["Good morning. How"])]);
    assert_eq!(news[0], Happening::Began { passage: PassageId(1), name: Some("Ada".into()) });
}

#[test]
fn a_quotation_mark_that_comes_after_its_sentence_is_not_lost() {
    let mut follower = Follower::default();
    let mut look = |at, text: &str| {
        let mut line = SeenLine::of(text);
        line.words.last_mut().unwrap().whole = false;
        follower.look(&Look { at: Moment::from_millis(at), lines: vec![line], ..Look::default() })
    };
    look(0, "\"Go away.");
    look(100, "\"Go away.");
    let late = look(200, "\"Go away.\"");
    assert_eq!(clauses(&late), [(1, "\"")]);
    look(300, "\"Go away.\" He l");
    look(400, "\"Go away.\" He left.");
    assert_eq!(clauses(&look(500, "\"Go away.\" He left.")), [(1, "He left.")]);
}

#[test]
fn what_the_game_takes_away_half_typed_is_said_as_far_as_it_was_read() {
    let mut follower = Follower::default();
    let mut look = |at, text: &str| {
        let mut line = SeenLine::of(text);
        line.words.last_mut().unwrap().whole = false;
        follower.look(&Look { at: Moment::from_millis(at), lines: vec![line], ..Look::default() })
    };
    look(0, "The old mill had bee");
    look(50, "The old mill had been emp");
    look(100, "Wh");
    let news = look(150, "Who is");
    assert_eq!(clauses(&news), [(1, "The old mill had been")]);
    assert_eq!(news.last(), Some(&Happening::Gone { passage: PassageId(1) }));
}

/// Sentences of ordinary words, long and short, with commas here and there.
fn sentence() -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "a", "I", "the", "of", "old", "well", "light", "never", "harbour", "window", "umbrella", "under",
        "stairs", "somebody", "left", "will", "burn", "bridge", "because", "and", "it's", "too", "quiet",
        "tonight",
    ]);
    let end = prop::sample::select(vec![".", "?", "!", "...", "."]);
    (prop::collection::vec((word, prop::bool::weighted(0.12)), 1..14), end).prop_map(|(words, end)| {
        let last = words.len() - 1;
        let words = words.iter().enumerate().map(|(index, (word, comma))| {
            let comma = if *comma && index < last { "," } else { "" };
            format!("{word}{comma}")
        });
        format!("{}{end}", words.collect::<Vec<_>>().join(" "))
    })
}

fn page() -> impl Strategy<Value = Page> {
    prop::collection::vec(sentence(), 1..4)
        .prop_map(|sentences| Page { text: sentences.join(" "), ..Page::default() })
}

/// Nobody can see that a line has been replaced if the next one looks the same as the end of it. If it
/// begins with the same words, somebody has to look while it is still short.
fn can_be_told_apart(page: &Page, next: &Page, letters_a_look: f64) -> bool {
    let same_beginning = page.text.split(' ').next() == next.text.split(' ').next();
    !page.text.ends_with(&next.text) && (!same_beginning || next.text.len() as f64 > 3.0 * letters_a_look)
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever is written, however fast it is typed and whenever somebody looks. `PROPTEST_CASES=5000`
    /// tries harder.
    #[test]
    fn any_text_is_said_once_and_in_order(
        pages in prop::collection::vec(page(), 1..6),
        speed in 15.0..150.0_f64,
        pause in 0.0..150.0_f64,
        width in 20..70_usize,
        looks_a_second in 10.0..30.0_f64,
        seed in any::<u64>(),
    ) {
        prop_assume!(pages.windows(2).all(|two| can_be_told_apart(&two[0], &two[1], speed / looks_a_second)));
        let game = Game { letters_a_second: Some(speed), pause, width, ..Game::default() };
        let eyes = Eyes { looks_a_second, irregular: 0.6, ..Eyes::PERFECT };
        let looks = game.perform(&pages).looks(eyes, seed);
        let verdict = compare(&written(&pages), &spoken(&follow(&looks)));
        prop_assert!(verdict.is_complete(), "{:?}", verdict);
        prop_assert!(verdict.words == bare_words(&written(&pages)).len());
    }
}
