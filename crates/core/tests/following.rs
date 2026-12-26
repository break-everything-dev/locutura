//! Whether every word of a game is said once, in order, and soon.

mod typist;

use locutura_core::{Follower, Happening, Look, Moment, PassageId, SeenLine};
use proptest::prelude::*;
use typist::{
    Eyes, Game, Page, Said, Verdict, bare_words, compare, delays, distance, follow, follow_ink, scripts,
    spoken, written,
};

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
fn a_clause_is_handed_out_a_moment_after_it_is_complete() {
    let mut all = Vec::new();
    for (_, pages) in scripts::all() {
        let performance = Game::default().perform(&pages);
        let looks = performance.ink_looks(20.0, 1);
        let times: Vec<_> = looks.iter().map(|(at, _)| *at).collect();
        all.extend(delays(&performance, &times, &follow_ink(&looks)).iter().map(|(_, millis)| *millis));
    }
    // It takes 120 ms until the last word counts as finished. What takes longer has no full stop.
    let soon = all.iter().filter(|&&millis| millis <= 200.0).count();
    assert!(soon * 10 >= all.len() * 9, "{soon} of {}: {all:?}", all.len());
    assert!(all.iter().all(|&millis| millis <= 900.0), "{all:?}");
}

#[test]
fn a_clause_knows_since_when_it_has_been_on_the_screen() {
    let performance = Game { letters_a_second: Some(20.0), ..Game::default() }.perform(&scripts::harbour());
    let complete: Vec<u64> = performance.words.iter().map(|(_, _, at)| *at as u64).collect();
    let since = |said: &Said| match &said.happening {
        Happening::Clause { since, .. } => Some(since.0.as_millis() as u64),
        _ => None,
    };
    // Whoever knows the ink says so exactly.
    let said = follow_ink(&performance.ink_looks(20.0, 1));
    let known: Vec<_> = said.iter().filter_map(since).collect();
    assert!(known.len() > 20 && known.iter().all(|since| complete.contains(since)), "{known:?}");
    // Otherwise it is the first look that shows the last letter: no more than one look later.
    for said in follow(&performance.looks(Eyes::PERFECT, 1)) {
        let Some(since) = since(&said) else { continue };
        let last = complete.iter().rev().find(|&&at| at <= since).copied().unwrap_or_default();
        assert!(since - last <= 50 && since as f64 <= said.at, "{since} for {last}");
    }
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
fn a_reader_that_looks_only_when_there_is_new_ink_misses_nothing() {
    for game in games() {
        for (name, pages) in scripts::all() {
            for looks_a_second in [10.0, 17.0, 30.0] {
                let said = follow_ink(&game.perform(&pages).ink_looks(looks_a_second, 1));
                let verdict = compare(&written(&pages), &spoken(&said));
                assert!(verdict.is_perfect(), "{name}, {game:?}, {looks_a_second} looks: {verdict:?}");
            }
        }
    }
}

#[test]
fn the_ink_shows_that_the_same_line_comes_again() {
    let pages = ["No!", "No!", "...", "...", "No!"].map(|text| Page { text: text.into(), ..Page::default() });
    for letters_a_second in [Some(150.0), None] {
        let game = Game { letters_a_second, ..Game::default() };
        let said = follow_ink(&game.perform(&pages).ink_looks(15.0, 1));
        let finished =
            said.iter().filter(|said| matches!(said.happening, Happening::Finished { .. })).count();
        assert_eq!((spoken(&said).as_str(), finished), ("No! No! ... ... No!", 5));
    }
}

#[test]
fn a_page_without_a_letter_is_complete_after_one_look() {
    for sign in ["…", "—", "……", "!?", "?", "「……」", "(...)"] {
        let mut follower = Follower::default();
        let mut news = Vec::new();
        let mut show = |follower: &mut Follower, at, text: &str| {
            let lines = vec![SeenLine::of(text)];
            let look =
                Look { at: Moment::from_millis(at), lines, still: true, fresh_page: true, ..Look::default() };
            news.extend(follower.look(&look));
            while let Some(due) = follower.due().filter(|due| *due < Moment::from_millis(at + 3000)) {
                news.extend(follower.unchanged(due));
            }
        };
        show(&mut follower, 0, "Say something.");
        show(&mut follower, 4000, sign);
        show(&mut follower, 8000, "Say something.");
        let texts: Vec<_> = news
            .iter()
            .filter_map(
                |news| if let Happening::Clause { text, .. } = news { Some(text.as_str()) } else { None },
            )
            .collect();
        assert_eq!(texts, ["Say something.", sign, "Say something."]);
        let finished = news.iter().filter(|news| matches!(news, Happening::Finished { .. })).count();
        assert_eq!(finished, 3, "{sign}");
    }
}

#[test]
fn a_text_goes_on_after_dots_that_were_told_on_their_own() {
    let mut follower = Follower::default();
    let mut news = Vec::new();
    for (at, text, fresh_page) in [(0, "…", true), (1000, "... What was that?", false)] {
        let at = Moment::from_millis(at);
        let look = Look { at, lines: vec![SeenLine::of(text)], still: true, fresh_page, ..Look::default() };
        news.extend(follower.look(&look));
    }
    let mut clauses = news
        .iter()
        .filter_map(|news| if let Happening::Clause { text, .. } = news { Some(text) } else { None });
    assert!(clauses.next_back().unwrap().ends_with("What was that?"), "{news:?}");
    assert_eq!(news.iter().filter(|news| matches!(news, Happening::Began { .. })).count(), 1);
}

#[test]
fn a_long_word_in_a_slow_game_is_no_pause() {
    let page = Page { text: "It is, unquestionably, incomprehensible to me".into(), ..Page::default() };
    let game = Game { letters_a_second: Some(9.0), ..Game::default() };
    let said = follow_ink(&game.perform(&[page]).ink_looks(20.0, 1));
    assert_eq!(said.iter().filter(|said| matches!(said.happening, Happening::Finished { .. })).count(), 1);
    assert_eq!(spoken(&said), "It is, unquestionably, incomprehensible to me");
}

/// Lets a follower see whole lines at the given times, in milliseconds.
fn see(looks: &[(u64, &str, &[&str])]) -> Vec<Happening> {
    let mut follower = Follower::default();
    let mut before = Vec::new();
    let mut look = |&(at, name, lines): &(u64, &str, &[&str])| {
        let lines: Vec<_> = lines.iter().map(|line| SeenLine::of(line)).collect();
        let still = lines == before;
        before.clone_from(&lines);
        let name = (!name.is_empty()).then(|| name.to_owned());
        Look { at: Moment::from_millis(at), name, lines, still, ..Look::default() }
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
    let mut look = |at, text: &str, still| {
        let mut line = SeenLine::of(text);
        line.words.last_mut().unwrap().whole = false;
        follower.look(&Look { at: Moment::from_millis(at), lines: vec![line], still, ..Look::default() })
    };
    look(0, "\"Go", false);
    assert_eq!(clauses(&look(100, "\"Go away.", true)), [(1, "\"Go away.")]);
    assert_eq!(clauses(&look(200, "\"Go away.\"", false)), [(1, "\"")]);
    look(300, "\"Go away.\" He l", false);
    assert_eq!(clauses(&look(500, "\"Go away.\" He left.", true)), [(1, "He left.")]);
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

/// Nobody can see that a line has been replaced if the next one looks the same. If the next one begins
/// with all of it, or with a word that could be a misreading, somebody has to look while it is still
/// short.
fn can_be_told_apart(page: &Page, next: &Page, letters_a_look: f64) -> bool {
    let (words, next_words) = (bare_words(&page.text), bare_words(&next.text));
    let is_near = |(one, other): (&String, &String)| distance(one, other) <= 1;
    let goes_on = next_words.len() >= words.len() && words.iter().zip(&next_words).all(is_near);
    let common = if goes_on { page.text.len() } else { next.text.len() };
    let same_beginning = is_near((&words[0], &next_words[0]));
    words != next_words && (!same_beginning || common as f64 > 3.0 * letters_a_look)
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
