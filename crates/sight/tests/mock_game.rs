//! Reads the made-up game with the real networks. `docs/sight.md` says how to get them.

#![expect(clippy::unwrap_used, clippy::expect_used, reason = "a test may fail")]
#![expect(clippy::print_stdout, reason = "whoever changes the reader wants to see what it got wrong")]

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use locutura_core::{Areas, Look, Moment, Picture, PixelArea};
use locutura_onnx::Runtime;
use locutura_sight::{AreaFinder, BoxReader, Glance, ModelPaths, SceneWords};
use locutura_testkit::{BoxLook, Stage, Story, Style, Truth, Typeface};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The time between two pictures.
const FRAME: Duration = Duration::from_millis(33);
/// How long somebody looks at a complete page.
const PAUSE: Duration = Duration::from_millis(1200);

/// The networks, where the environment says that they are.
struct Files {
    runtime: Runtime,
    folder: PathBuf,
}

impl Files {
    fn open() -> Self {
        let library = std::env::var("LOCUTURA_ONNXRUNTIME").expect("LOCUTURA_ONNXRUNTIME names the library");
        let folder = std::env::var("LOCUTURA_MODELS").expect("LOCUTURA_MODELS names the folder").into();
        Self { runtime: Runtime::open(Path::new(&library)).unwrap(), folder }
    }

    fn paths(&self, model: &str) -> ModelPaths {
        ModelPaths {
            lines: self.folder.join(format!("{model}.onnx")),
            letters: self.folder.join(format!("{model}.yml")),
            detector: self.folder.join("detector.onnx"),
        }
    }

    fn finder(&self) -> AreaFinder {
        AreaFinder::open(&self.runtime, &self.paths("small").detector).unwrap()
    }
}

/// What the reader has understood of one page.
#[derive(Debug, Default)]
struct Heard {
    text: String,
    name: Option<String>,
    fresh_pages: usize,
    /// How long after the last letter the last word came.
    late: Duration,
}

/// Plays the game page by page.
struct Game {
    stage: Stage,
    reader: BoxReader,
    areas: Areas,
    now: Duration,
    picture: Picture,
}

impl Game {
    fn new(files: &Files, model: &str, story: Story, style: Style) -> Self {
        let mut stage = Stage::new(story, style, WIDTH, HEIGHT);
        let mut picture = Picture::default();
        stage.draw(1, Duration::from_secs(60), &mut picture);
        let areas = files.finder().find(&picture).unwrap().expect("the box can be found").areas;
        let reader = BoxReader::open(&files.runtime, &files.paths(model)).unwrap();
        Self { stage, reader, areas, now: Duration::from_secs(1), picture }
    }

    fn page(&mut self, beat: usize) -> (Heard, Truth) {
        let typed = self.stage.typing_time(beat);
        let mut heard = Heard::default();
        let mut since = Duration::ZERO;
        while since < typed + PAUSE {
            self.stage.draw(beat, since, &mut self.picture);
            let text = self.picture.part(self.areas.text.unwrap().in_pixels(WIDTH, HEIGHT));
            let name = self.areas.name.map(|name| self.picture.part(name.in_pixels(WIDTH, HEIGHT)));
            let mut at = self.now + since;
            let next = at + FRAME;
            while at < next {
                if let Some(look) = self.reader.look(&text, name.as_ref(), Moment(at)).unwrap() {
                    heard.fresh_pages += usize::from(look.fresh_page);
                    let text = said(&look);
                    if text != heard.text {
                        heard.late = at.saturating_sub(self.now + typed);
                    }
                    (heard.text, heard.name) = (text, look.name);
                }
                let Some(due) = self.reader.due() else { break };
                at = due.0.max(at);
            }
            since += FRAME;
        }
        self.now += since;
        (heard, self.stage.draw(beat, since, &mut self.picture))
    }
}

fn said(look: &Look) -> String {
    look.words().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// How many words are wrong, missing or too many.
fn mistakes(said: &str, truth: &str) -> usize {
    // What a voice makes of it is the same with either kind of apostrophe or dots.
    let plain = |text: &str| text.replace('’', "'").replace('…', "...").replace(['“', '”'], "\"");
    let (said, truth) = (plain(said), plain(truth));
    let (said, truth): (Vec<_>, Vec<_>) =
        (said.split_whitespace().collect(), truth.split_whitespace().collect());
    let mut costs: Vec<usize> = (0..=truth.len()).collect();
    for (row, word) in said.iter().enumerate() {
        let mut before = std::mem::replace(&mut costs[0], row + 1);
        for (at, wanted) in truth.iter().enumerate() {
            let cost = (before + usize::from(word != wanted)).min(costs[at] + 1).min(costs[at + 1] + 1);
            before = std::mem::replace(&mut costs[at + 1], cost);
        }
    }
    costs[truth.len()]
}

/// Plays all pages and says which part of the words was wrong.
fn play(files: &Files, model: &str, name: &str, style: Style) -> f32 {
    let mut game = Game::new(files, model, Story::sample(), style);
    let (mut wrong, mut words, mut late, mut pages) = (0, 0, Duration::ZERO, 0);
    for beat in 0..game.stage.story().beats.len() {
        let (heard, truth) = game.page(beat);
        let mistakes = mistakes(&heard.text, &truth.full);
        if mistakes > 0 {
            println!("  {}\n  {}", truth.full, heard.text);
        }
        let plate = truth.plate.map(|plate| plate.text);
        if plate != heard.name {
            println!("  {plate:?} was read as {:?}", heard.name);
        }
        wrong += mistakes;
        words += truth.full.split_whitespace().count();
        late = late.max(heard.late);
        pages += heard.fresh_pages;
        assert!(beat == 0 || heard.fresh_pages == 1, "{name}, page {beat}: {} new pages", heard.fresh_pages);
    }
    let part = 100.0 * wrong as f32 / words as f32;
    println!("{model}, {name}: {part:.1} % of {words} words wrong, {pages} pages, up to {late:?} late");
    part
}

#[test]
#[ignore = "needs the models"]
fn reads_the_game_in_all_its_looks() {
    let files = Files::open();
    let usual = Style::default();
    let looks = [
        ("as usual", usual),
        ("all at once", Style { letters_per_second: 0.0, ..usual }),
        ("dark on light, with serifs", Style { text_box: BoxLook::Paper, typeface: Typeface::Book, ..usual }),
        ("letters that fade in", Style { letter_fade: Duration::from_millis(150), ..usual }),
        ("a moving picture behind a thin box", Style { moving: true, opacity: 0.55, ..usual }),
        ("small and stretched", Style { stretched: 1.5, ..usual }),
    ];
    let wrong: Vec<_> = looks.map(|(name, style)| (name, play(&files, "small", name, style))).into();
    for (name, wrong) in wrong {
        assert!(wrong <= 3.0, "{name}: {wrong} %");
    }
}

#[test]
#[ignore = "needs the models"]
fn pages_without_a_letter_are_pages_too() {
    /// What stands on the page, and how it is told.
    const SIGNS: [(&str, &str); 12] = [
        ("...", "…"),
        ("…", "…"),
        ("......", "…"),
        (".", "…"),
        ("—", "—"),
        ("!?", "!?"),
        ("!", "!"),
        ("?", "?"),
        ("...!", "…!"),
        ("(...)", "…"),
        ("“...”", "…"),
        ("\"...\"", "…"),
    ];
    let files = Files::open();
    let pages = SIGNS.map(|(sign, _)| format!("Ada: {sign}\nThe harbour was quiet, and nobody spoke.\n"));
    let story =
        format!("Cast: Ada\nThe rain had stopped.\nAda: Is anybody there at this hour?\n{}", pages.concat());
    let usual = Style::default();
    let looks = [
        ("as usual", usual),
        ("all at once", Style { letters_per_second: 0.0, ..usual }),
        ("dark on light, with serifs", Style { text_box: BoxLook::Paper, typeface: Typeface::Book, ..usual }),
        ("a moving picture behind a thin box", Style { moving: true, opacity: 0.55, ..usual }),
        ("small and stretched", Style { stretched: 1.5, ..usual }),
    ];
    let mut wrong = Vec::new();
    for (name, style) in looks {
        let mut game = Game::new(&files, "small", Story::parse(&story).unwrap(), style);
        for beat in 0..game.stage.story().beats.len() {
            let (heard, truth) = game.page(beat);
            let sign = SIGNS.iter().find(|(sign, _)| *sign == truth.full);
            let is_right = sign.is_none_or(|(_, told)| mistakes(&heard.text, told) == 0);
            let has_name = beat == 0 || heard.name == truth.plate.map(|plate| plate.text);
            if !is_right || !has_name || (beat > 0 && heard.fresh_pages != 1) {
                wrong.push(format!("{name}, {}: {heard:?}", truth.full));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "needs the models"]
fn the_small_network_reads_it_too() {
    let wrong = play(&Files::open(), "tiny", "as usual", Style::default());
    assert!(wrong <= 8.0, "{wrong} %");
}

#[test]
#[ignore = "needs the models"]
fn finds_the_box_and_the_plate() {
    let files = Files::open();
    let mut finder = files.finder();
    let mut stage = Stage::new(Story::sample(), Style::default(), WIDTH, HEIGHT);
    let mut picture = Picture::default();
    let holds = |area: PixelArea, inner: PixelArea| {
        let middle = (inner.left + inner.width / 2, inner.top + inner.height / 2);
        (area.left..area.left + area.width).contains(&middle.0)
            && (area.top..area.top + area.height).contains(&middle.1)
            && area.left <= inner.left + 2
            && area.left + area.width + 2 >= inner.left + inner.width
    };
    let (mut found, mut pages) = (0, 0);
    for beat in 0..stage.story().beats.len() {
        let truth = stage.draw(beat, Duration::from_secs(60), &mut picture);
        if truth.lines.is_empty() || !truth.choices.is_empty() {
            continue;
        }
        pages += 1;
        let Some(proposal) = finder.find(&picture).unwrap() else { continue };
        let text = proposal.areas.text.unwrap().in_pixels(WIDTH, HEIGHT);
        let name = proposal.areas.name.map(|name| name.in_pixels(WIDTH, HEIGHT));
        let right = truth.lines.iter().all(|line| holds(text, line.area))
            && truth.plate.as_ref().is_none_or(|plate| name.is_some_and(|name| holds(name, plate.area)));
        found += usize::from(right);
        println!("page {beat}: {} ({:.2})", if right { "right" } else { "wrong" }, proposal.confidence);
    }
    assert!(found * 10 >= pages * 9, "{found} of {pages}");
}

#[test]
#[ignore = "needs the models"]
fn sees_sounds_and_choices_and_that_the_place_has_changed() {
    let files = Files::open();
    let mut scene = SceneWords::open(&files.runtime, &files.paths("small")).unwrap();
    let mut stage = Stage::new(Story::sample(), Style::default(), WIDTH, HEIGHT);
    let mut picture = Picture::default();
    stage.draw(1, Duration::from_secs(60), &mut picture);
    let areas = files.finder().find(&picture).unwrap().unwrap().areas;
    let (mut missed, mut extra) = (Vec::new(), Vec::new());
    let mut place = None;
    let mut before: Option<Glance> = None;
    for beat in 0..stage.story().beats.len() {
        let mut told = Vec::new();
        for since in [60_000, 60_700, 61_400] {
            let truth = stage.draw(beat, Duration::from_millis(since), &mut picture);
            told.extend(scene.look(&picture, &areas, true).unwrap());
            if since == 61_400 {
                let wanted = truth.sound.iter().chain(&truth.choices).map(|written| written.text.clone());
                for wanted in wanted {
                    match told.iter().position(|word| word.text.eq_ignore_ascii_case(&wanted)) {
                        Some(at) => println!("page {beat}: {:?} {wanted}", told.remove(at).kind),
                        None => missed.push(wanted),
                    }
                }
                extra.extend(told.drain(..).map(|word| word.text));
            }
        }
        let glance = Glance::at(&picture);
        let now = stage.story().beats[beat].place;
        if let Some(before) = &before {
            assert_eq!(glance.is_another_scene(before), place != Some(now), "page {beat}");
        }
        (place, before) = (Some(now), Some(glance));
    }
    assert!(missed.is_empty() && extra.is_empty(), "missed: {missed:?}, too many: {extra:?}");
}
