//! What a player would notice: which words come, when, and which do not.

use locutura_core::{Area, Look, Moment, PixelArea};

use super::*;
use crate::drawn::{Knowing, Pen, Sheet};

/// Somebody plays: the box is drawn, and the reader looks at it thirty times a second.
struct Play {
    reader: Reader<Knowing>,
    networks: Knowing,
    now: u64,
    /// What stands in the box besides the text.
    around: Sheet,
    pen: Pen,
    centred: bool,
    looks: Vec<Look>,
}

const FRAME: u64 = 33;
const LEFT: u32 = 40;
const DISTANCE: u32 = 42;

impl Play {
    fn new() -> Self {
        Self::on(Sheet::dark())
    }

    fn on(around: Sheet) -> Self {
        let networks = Knowing::default();
        Self {
            reader: Reader::new(networks.clone()),
            networks,
            now: 1000,
            around,
            pen: Pen::default(),
            centred: false,
            looks: Vec::new(),
        }
    }

    /// A game that has been played for a while: how it looks has been learnt.
    fn known() -> Self {
        let mut play = Self::new();
        play.get_to_know();
        play
    }

    fn get_to_know(&mut self) {
        for text in [
            "This is the first page of all\nand it was here before.",
            "Another one comes behind it\nthat is as long.",
        ] {
            self.show(text, 1000);
            self.show("", 200);
        }
        self.looks.clear();
        self.networks.asked();
    }

    fn sheet(&self, text: &str) -> Sheet {
        let mut sheet = self.around.clone();
        for (number, line) in text.split('\n').enumerate().filter(|(_, line)| !line.is_empty()) {
            let left =
                if self.centred { (sheet.picture.width() - Sheet::length(line, self.pen)) / 2 } else { LEFT };
            sheet.write(left, 20 + DISTANCE * number as u32, line, self.pen);
        }
        sheet
    }

    /// Shows a picture for a while. The reader is called as its documentation demands.
    fn show_sheet(&mut self, sheet: &Sheet, millis: u64) {
        self.networks.show(sheet);
        self.look(sheet, self.now);
        let end = self.now + millis;
        while let Some(due) = self.reader.due.filter(|due| due.0.as_millis() < u128::from(end)) {
            let at = (due.0.as_nanos().div_ceil(1_000_000) as u64).max(self.now);
            self.look(sheet, at);
            self.now = at;
        }
        self.now = end;
    }

    fn look(&mut self, sheet: &Sheet, at: u64) {
        let look = self.reader.look(&sheet.picture, None, Moment::from_millis(at)).unwrap();
        self.looks.extend(look);
    }

    fn show(&mut self, text: &str, millis: u64) {
        let sheet = self.sheet(text);
        self.show_sheet(&sheet, millis);
    }

    /// Types a text after what is there already, a letter in every picture.
    fn type_after(&mut self, before: &str, text: &str) {
        for (at, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
            self.show(&format!("{before}{}", &text[..at]), FRAME);
        }
    }

    fn type_text(&mut self, text: &str) {
        self.type_after("", text);
    }

    /// What the last look said, line by line. A word that may still grow ends with `~`.
    fn said(&self) -> String {
        self.looks.last().map(said).unwrap_or_default()
    }

    /// How many new pages the looks have announced.
    fn pages(&self) -> usize {
        self.looks.iter().filter(|look| look.fresh_page).count()
    }
}

fn said(look: &Look) -> String {
    let word = |word: &SeenWord| format!("{}{}", word.text, if word.whole { "" } else { "~" });
    let line = |line: &SeenLine| line.words.iter().map(word).collect::<Vec<_>>().join(" ");
    look.lines.iter().map(line).collect::<Vec<_>>().join(" / ")
}

#[test]
fn words_come_while_the_game_types_and_never_by_halves() {
    let mut play = Play::known();
    let text = "Somebody has left\nthe window open.";
    play.type_text(text);
    play.show(text, 1000);
    let words: Vec<_> = text.split_whitespace().collect();
    for look in &play.looks {
        for word in look.words() {
            assert!(words.contains(&word.text.as_str()), "{}", said(look));
            assert_eq!(word.whole, word.text != "open.", "{}", said(look));
        }
    }
    assert_eq!(play.said(), "Somebody has left / the window open.~");
    assert!(play.looks.last().unwrap().still);
    let first = play.looks.iter().find(|look| !look.is_empty()).unwrap();
    assert_eq!(said(first), "Somebody has", "two words are read together");
    assert!(!first.still);
}

#[test]
fn the_last_word_of_a_clause_waits_for_no_other_one() {
    let mut play = Play::known();
    for (text, clause) in [("It was late, and we", "It was late,"), ("Now sit down! It is", "Now sit down!")]
    {
        play.type_text(text);
        assert!(play.looks.iter().any(|look| said(look) == clause), "{clause}");
        play.show("", 200);
    }
    let texts: Vec<_> = play.looks.iter().map(said).collect();
    assert!(!texts.contains(&"It".to_owned()), "others are still read in pairs: {texts:?}");
}

#[test]
fn a_word_that_was_only_shown_as_context_is_not_said_again() {
    let mut play = Play::known();
    let text = "Not now, I will not go.";
    play.type_text(text);
    play.show(text, 900);
    assert_eq!(play.said(), "Not now, I will not go.~");
}

#[test]
fn a_word_knows_when_its_last_letter_came() {
    let mut play = Play::known();
    let begin = play.now;
    play.type_text("Two of us");
    play.show("Two of us", 1000);
    let words = play.looks.last().unwrap().words();
    let since: Vec<_> =
        words.map(|word| (word.since.unwrap().0.as_millis() as u64 - begin) / FRAME).collect();
    assert_eq!(since, [2, 5, 8], "in pictures of one letter each");
}

#[test]
fn every_letter_is_read_about_once() {
    let mut play = Play::known();
    let text = "Nobody had been up there for forty years";
    play.type_text(text);
    play.show(text, 1000);
    let (reads, _) = play.networks.asked();
    assert!(reads <= 6, "eight words were read in {reads} goes");
}

#[test]
fn a_picture_that_does_not_change_costs_nothing() {
    let mut play = Play::known();
    play.show("It is late.", 3000);
    play.networks.asked();
    let sheet = play.sheet("It is late.");
    let looks = play.looks.len();
    for _ in 0..100 {
        play.show_sheet(&sheet, FRAME);
    }
    assert_eq!(play.networks.asked(), (0, 0));
    assert_eq!(play.looks.len(), looks);
    assert_eq!(play.reader.due, None, "only a new picture can bring news");
}

#[test]
fn a_new_page_is_announced_even_if_it_says_the_same() {
    let mut play = Play::known();
    for _ in 0..2 {
        play.type_text("I know.");
        play.show("I know.", 800);
        assert_eq!(play.said(), "I know.~");
    }
    assert_eq!(play.pages(), 2);
}

#[test]
fn a_box_that_blinks_shows_no_new_page() {
    let mut play = Play::known();
    play.show("Wait for me here.", 900);
    assert_eq!(play.pages(), 1);
    play.show("", 100);
    assert_eq!(play.said(), "", "an empty box is news");
    play.show("Wait for me here.", 900);
    assert_eq!(play.said(), "Wait for me here.~");
    assert_eq!(play.pages(), 1);
}

#[test]
fn text_that_is_there_at_once_is_read_at_once() {
    let mut play = Play::known();
    let before = play.now;
    play.show("There was no answer at all,\nonly the wind.", 1000);
    assert_eq!(play.said(), "There was no answer at all, / only the wind.~");
    let complete = play.looks.iter().find(|look| look.still).unwrap();
    assert!(complete.at.0.as_millis() <= u128::from(before) + 150);
    play.show("Then a door fell shut.", 1000);
    assert_eq!(play.said(), "Then a door fell shut.~");
    assert_eq!(play.pages(), 2);
}

#[test]
fn a_longer_text_in_the_place_of_a_short_one_is_a_new_page() {
    let mut play = Play::known();
    play.show("Hut.", 1000);
    play.show("Hundred steps down, and not a lamp.", 1000);
    assert_eq!(play.said(), "Hundred steps down, and not a lamp.~");
    assert_eq!(play.pages(), 2);
}

#[test]
fn a_text_that_goes_on_all_at_once_is_the_same_page() {
    let mut play = Play::known();
    play.show("Well, I", 1000);
    play.show("Well, I suppose we could ask her.", 1000);
    assert_eq!(play.said(), "Well, I suppose we could ask her.~");
    assert_eq!(play.pages(), 1);
}

#[test]
fn text_that_is_taken_away_half_typed_makes_room_for_the_next() {
    let mut play = Play::known();
    play.type_text("I never wanted any of th");
    play.type_text("Be quiet!");
    play.show("Be quiet!", 500);
    assert_eq!(play.said(), "Be quiet!~");
    assert_eq!(play.pages(), 2);
    assert!(!play.looks.iter().any(|look| look.words().any(|word| word.text == "th")), "half a word");
}

#[test]
fn a_word_that_goes_on_after_a_pause_is_read_again() {
    let mut play = Play::known();
    play.type_text("Well, I sup");
    play.show("Well, I sup", 700);
    assert_eq!(play.said(), "Well, I sup~");
    play.type_after("Well, I sup", "pose so.");
    play.show("Well, I suppose so.", 700);
    assert_eq!(play.said(), "Well, I suppose so.~");
    assert_eq!(play.pages(), 1);
}

#[test]
fn the_sign_for_next_is_no_word() {
    let mut play = Play::known();
    let text = "Good night, then.";
    play.type_text(text);
    play.show(text, 600);
    assert!(play.looks.last().unwrap().still);
    let looks = play.looks.len();
    for _ in 0..3 {
        let mut sheet = play.sheet(text);
        sheet.write(Sheet::length(text, play.pen) + LEFT + 14, 20, "▼", play.pen);
        sheet.write(840, 160, "▼", play.pen);
        play.show_sheet(&sheet, 500);
        play.show(text, 500);
    }
    assert_eq!(play.looks.len(), looks, "the text rests, whatever blinks");
    assert_eq!(play.said(), "Good night, then.~");
    assert_eq!(play.pages(), 1);
}

#[test]
fn a_short_word_at_the_end_is_not_taken_for_that_sign() {
    let mut play = Play::known();
    for text in ["He asked me in.", "It took all three of\nus."] {
        play.type_text(text);
        play.show(text, 900);
        assert_eq!(play.said(), text.replace('\n', " / ") + "~");
        play.show("", 200);
    }
}

#[test]
fn a_page_to_which_more_is_added_stays_the_same_page() {
    let mut play = Play::known();
    play.type_text("One.");
    play.show("One.", 900);
    play.type_after("One.\n", "And two.");
    play.show("One.\nAnd two.", 900);
    assert_eq!(play.said(), "One. / And two.~");
    assert_eq!(play.pages(), 1);
}

#[test]
fn centred_lines_are_read_although_they_move() {
    let mut play = Play::new();
    play.centred = true;
    play.get_to_know();
    let text = "In the middle of it all\nstood a tree";
    play.type_text(text);
    play.show(text, 900);
    assert_eq!(play.said(), "In the middle of it all / stood a tree~");
    assert_eq!(play.pages(), 1);
    let (reads, _) = play.networks.asked();
    assert!(reads <= 8, "{reads}");
}

#[test]
fn words_in_another_colour_are_learnt_and_not_missed_again() {
    let mut play = Play::known();
    let marked = Pen { colour: [60, 170, 250], ..Pen::default() };
    let mut sheet = play.around.clone();
    let end = sheet.write(LEFT, 20, "They call it the", play.pen);
    let end = sheet.write(end + 10, 20, "Ember Gate", marked);
    sheet.write(end + 10, 20, "in this town.", play.pen);
    play.show_sheet(&sheet, 1000);
    assert_eq!(play.said(), "They call it the Ember Gate in this town.~");
    play.show("Never heard of it.", 1000);
    play.looks.clear();
    play.show_sheet(&sheet, 200);
    let first = play.looks.iter().find(|look| look.words().count() > 5).unwrap();
    assert_eq!(said(first), "They call it the Ember Gate in this town.~", "the second time it is known");
}

#[test]
fn a_menu_and_the_edge_of_the_box_do_not_disturb() {
    let mut around = Sheet::dark();
    for (left, top, width, height) in [(4, 4, 3, 190), (893, 4, 3, 190), (4, 4, 890, 3), (4, 192, 890, 3)] {
        around.fill(PixelArea { left, top, width, height }, [255; 3]);
    }
    around.write(300, 170, "Save Load Skip Auto", Pen { size: 14, ..Pen::default() });
    let mut play = Play::on(around);
    play.get_to_know();
    let text = "The tide comes in\nat six.";
    play.type_text(text);
    play.show(text, 900);
    assert_eq!(play.said(), "The tide comes in / at six.~");
    assert_eq!(play.pages(), 1);
}

/// A game that writes the name of whoever speaks into the first line of its box.
fn with_names_in_the_box() -> Play {
    let mut play = Play::new();
    for text in
        ["This is the first page of all\nand it was here before.", "Nobody saw me when I left\nthe house."]
    {
        play.show(&format!("Mirabel\n{text}"), 1000);
        play.show("", 200);
    }
    play.looks.clear();
    play
}

#[test]
fn a_box_that_cuts_the_text_off_is_made_wider() {
    let marked = Area::new(0.2, 0.7, 0.5, 0.2).unwrap();
    let mut play = Play::known();
    play.show("There is room for this.", 1000);
    assert_eq!(play.reader.wider(marked), None);
    // The end of the line is behind the edge.
    let mut sheet = Sheet::dark();
    sheet.write(600, 20, "but there is hardly any for that", play.pen);
    play.show_sheet(&sheet, 1000);
    let wider = play.reader.wider(marked).unwrap();
    assert_eq!((wider.left(), wider.top()), (0.2, 0.7));
    assert!((wider.height() - 0.2).abs() < 0.001);
    assert!(wider.width() > 0.52 && wider.width() < 0.7);
}

#[test]
fn a_page_of_nothing_but_dots_is_a_page() {
    let mut play = Play::known();
    play.type_text("Say something.");
    play.show("Say something.", 1000);
    let signs = [
        ("...", "…"),
        ("......", "…"),
        ("—", "—"),
        ("!", "!"),
        ("?!", "?!"),
        ("...?", "…?"),
        ("(...)", "…"),
        ("\"...\"", "…"),
        ("...", "…"),
    ];
    for (dots, sign) in signs {
        play.show("", 200);
        play.looks.clear();
        play.type_text(dots);
        play.show(dots, 4000);
        let told: Vec<_> = play.looks.iter().filter(|look| !look.is_empty()).collect();
        assert_eq!(told.len(), 1, "it is told once");
        assert_eq!(said(told[0]), sign);
        assert!(told[0].still);
        assert_eq!(play.pages(), 1, "{dots}");
        assert_eq!(play.reader.due, None, "and then there is nothing to wait for");
    }
    // The next page follows at once.
    play.looks.clear();
    play.type_text("Say something.");
    play.show("Say something.", 1000);
    assert_eq!((play.said().as_str(), play.pages()), ("Say something.~", 1));
}

#[test]
fn whoever_is_silent_next_has_a_page_of_their_own() {
    let mut play = with_names_in_the_box();
    for (page, name) in [
        ("Mirabel\nNobody saw me when I left.", "Mirabel"),
        ("Mirabel\n...", "Mirabel"),
        ("Tom\n...", "Tom"),
        ("Tom\n?", "Tom"),
        ("Mirabel\n?", "Mirabel"),
        ("Mirabel\n...", "Mirabel"),
        ("Tom\n... Is anybody there at this hour?", "Tom"),
    ] {
        play.looks.clear();
        play.show(page, 1500);
        play.show(page, 1500);
        assert_eq!((play.pages(), play.looks.last().unwrap().name.as_deref()), (1, Some(name)), "{page}");
    }
}

#[test]
fn a_text_that_goes_on_after_the_dots_is_the_same_page() {
    let mut play = Play::known();
    play.type_text("Say something.");
    play.show("Say something.", 1000);
    play.looks.clear();
    play.type_text("...");
    play.show("...", 900);
    play.type_after("...", "what?");
    play.show("...what?", 900);
    assert_eq!((play.said().as_str(), play.pages()), ("...what?~", 1));
}

#[test]
fn a_marker_or_what_is_left_of_a_page_is_no_page_of_dots() {
    let mut play = Play::known();
    play.type_text("Say something.");
    play.show("Say something.", 1000);
    play.looks.clear();
    for _ in 0..4 {
        let mut sheet = play.around.clone();
        sheet.write(840, 160, "▼", play.pen);
        play.show_sheet(&sheet, 500);
        let mut sheet = play.around.clone();
        sheet.write(800, 160, "...", play.pen);
        play.show_sheet(&sheet, 500);
    }
    // The letters vanish bit by bit.
    for left in [40, 44, 47] {
        let mut sheet = play.around.clone();
        sheet.write(left, 20, "..", play.pen);
        play.show_sheet(&sheet, 100);
    }
    play.show("", 1000);
    assert!(play.looks.iter().all(Look::is_empty), "{}", play.said());
}

#[test]
fn a_name_in_the_box_is_not_part_of_the_text() {
    let mut play = with_names_in_the_box();
    play.show("Tom\nNobody asked you anything,\nas far as I know.", 1000);
    assert_eq!(play.said(), "Nobody asked you anything, / as far as I know.~");
    assert_eq!(play.looks.last().unwrap().name.as_deref(), Some("Tom"));
}

#[test]
fn a_short_text_in_the_place_of_the_name_is_read() {
    let mut play = with_names_in_the_box();
    play.show("Tom\nIs anybody there at this hour?", 1000);
    play.show("", 200);
    play.type_text("No answer.");
    play.show("No answer.", 1500);
    assert_eq!(play.said(), "No answer.~");
    assert_eq!(play.looks.last().unwrap().name, None, "nobody speaks");
}

#[test]
fn a_short_first_line_is_not_left_out() {
    let mut play = Play::known();
    for text in
        ["No.\nNot this time, and not ever again.", "The rain went on until the morning,\nand so did we."]
    {
        play.show(text, 1000);
        assert_eq!(play.said(), text.replace('\n', " / ") + "~");
        play.show("", 200);
    }
}

#[test]
fn a_page_of_many_lines_grows_and_scrolls() {
    let mut play = Play::on(Sheet::new(900, 600, [70, 30, 30]));
    let mut lines: Vec<String> = ["one", "seven", "a lamp", "nobody", "the old bridge", "rain", "two boats"]
        .iter()
        .map(|what| format!("there was {what} in it"))
        .collect();
    play.show(&lines.join("\n"), 1000);
    assert_eq!(play.looks.last().unwrap().lines.len(), 7);
    // The oldest line leaves at the top, and a new one comes at the bottom.
    lines.remove(0);
    lines.push("and that was the end".to_owned());
    play.show(&lines.join("\n"), 1000);
    assert_eq!(play.pages(), 1);
    assert!(play.said().ends_with("and that was the end~"), "{}", play.said());
    assert_eq!(play.looks.last().unwrap().lines.len(), 7);
}

#[test]
fn a_script_without_blanks_is_read_in_pieces_while_it_is_typed() {
    let mut play = Play::new();
    play.show("雨の音が聞こえる。だれもいない部屋で、", 1000);
    play.show("", 200);
    play.looks.clear();
    let text = "古い時計が鳴っていた。十二回目の鐘のあと、";
    play.type_text(text);
    let during: Vec<_> = play.looks.iter().filter(|look| !look.is_empty() && !look.still).map(said).collect();
    assert!(during.len() > 3, "{during:?}");
    for said in &during {
        let read = said.trim_end_matches('~').replace(' ', "");
        assert!(text.starts_with(&read), "{said}");
    }
    play.show(text, 1000);
    assert_eq!(play.said(), "古い時計が鳴っていた。 十二回目の鐘のあと、~");
}

#[test]
fn a_box_without_text_is_reported_after_a_while() {
    let mut play = Play::new();
    let empty = Sheet::dark();
    play.show_sheet(&empty, 25_000);
    assert_eq!(play.reader.trouble, Some(Trouble::NoText));
    let (reads, finds) = play.networks.asked();
    assert_eq!(reads, 0);
    assert_eq!(finds, 2, "the same picture says the same");
    play.show_sheet(&empty, 600_000);
    assert_eq!(play.networks.asked(), (0, 0));
    play.show("Here I am, at last.", 6000);
    assert_eq!(play.said(), "Here I am, at last.~");
    assert_eq!(play.reader.trouble, None);
}

#[test]
fn a_few_letters_that_stay_are_not_doubted_for_ever() {
    let mut play = Play::new();
    play.show("No.", 5000);
    assert!(play.networks.asked().1 > 0);
    play.show("No.", 600_000);
    assert_eq!(play.networks.asked().1, 0);
    // They may have been too few to learn from, so the next page is looked at with fresh eyes.
    play.show("Nobody had told him about the harbour.", 2000);
    assert!(play.networks.asked().1 > 0);
    assert_eq!(play.said(), "Nobody had told him about the harbour.~");
}

#[test]
fn letters_of_another_size_are_learnt_anew() {
    let mut play = Play::known();
    play.pen.size = 50;
    play.show("Now everything is larger.", 3000);
    assert_eq!(play.said(), "Now everything is larger.~");
}

/// Large letters in the colour of a title.
fn title() -> Pen {
    Pen { colour: [40, 160, 250], size: 56, ..Pen::default() }
}

#[test]
fn what_was_learnt_from_the_title_of_the_game_does_not_stay() {
    let mut play = Play::new();
    let mut sheet = play.around.clone();
    sheet.write(LEFT, 60, "Calder Point", title());
    sheet.write(LEFT, 140, "Special edition", play.pen);
    play.show_sheet(&sheet, 3000);
    assert!(play.looks.iter().all(Look::is_empty), "a title is not the story: {}", play.said());
    // The title goes, and the picture behind it changes for a while.
    for shade in 0..60 {
        play.show_sheet(&Sheet::new(900, 200, [70, 30, 30 + shade]), 50);
    }
    play.looks.clear();
    for text in ["The ferry leaves at half past six.", "Nobody has seen it come back."] {
        play.type_text(text);
        play.show(text, 1500);
        assert_eq!(play.said(), text.to_owned() + "~");
        play.show("", 200);
    }
}

#[test]
fn a_row_of_buttons_that_is_there_first_is_not_taken_for_the_text() {
    let mut around = Sheet::dark();
    let small = Pen { size: 18, colour: [200; 3], ..Pen::default() };
    for (at, label) in ["Back", "Skip", "Auto", "Save"].iter().enumerate() {
        around.write(200 + 90 * at as u32, 170, label, small);
    }
    let mut play = Play::on(around);
    play.show("", 4000);
    for text in ["The ferry leaves at half past six.", "Nobody has seen it come back."] {
        play.type_text(text);
        play.show(text, 1500);
        assert_eq!(play.said(), text.to_owned() + "~");
        play.show("", 400);
        assert_eq!(play.said(), "");
    }
}

#[test]
fn a_page_of_dots_teaches_nothing() {
    let mut play = Play::known();
    for text in ["One line of the story,", "and one more of it,", "and the third one."] {
        play.type_text(text);
        play.show(text, 1000);
    }
    let mut sheet = play.around.clone();
    // The detector sees something small, and so the reader thinks that it knows new letters.
    sheet.write(LEFT, 40, "nnnnnnn", Pen { size: 12, ..play.pen });
    play.show_sheet(&sheet, 2500);
    play.type_text("Does anyone use a front door?");
    play.show("Does anyone use a front door?", 1500);
    assert_eq!(play.said(), "Does anyone use a front door?~");
}

#[test]
fn a_game_that_changes_its_letters_is_followed_and_its_old_ones_are_known_again() {
    let mut play = Play::known();
    let usual = play.pen;
    let other = Pen { colour: [40, 90, 200], size: 38, ..Pen::default() };
    for (pen, text) in [
        (other, "These words wear other clothes."),
        (usual, "And these are as usual again."),
        (other, "The others have come back."),
    ] {
        play.pen = pen;
        play.show(text, 3000);
        assert_eq!(play.said(), text.to_owned() + "~");
        play.show("", 300);
    }
    // The third time both are known, and the detector has nothing to say.
    play.pen = usual;
    let before = play.now;
    play.show("Nothing new here.", 1500);
    let first = play.looks.iter().find(|look| look.at >= Moment::from_millis(before) && !look.is_empty());
    let waited = first.unwrap().at.since(Moment::from_millis(before));
    assert!(waited < Duration::from_millis(600), "{waited:?}");
}

#[test]
fn a_game_that_stutters_does_not_make_half_words() {
    let mut play = Play::known();
    let text = "Professor Harrow is late again";
    for (at, _) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
        // It stands still in the middle of "Professor", "Harrow" and "again".
        play.show(&text[..at], if [5, 13, 28].contains(&at) { 300 } else { FRAME });
    }
    play.show(text, 1000);
    let words: Vec<&str> = text.split(' ').collect();
    for look in &play.looks {
        assert!(look.words().all(|word| words.contains(&word.text.as_str())), "{}", said(look));
    }
    assert_eq!(play.said(), text.to_owned() + "~");
}

#[test]
fn the_end_of_a_sentence_does_not_wait_for_a_stutter() {
    let mut play = Play::known();
    for (text, longest) in [("He is late.", 200), ("\"He is late.\"", 200), ("He is late", 520)] {
        play.type_text(text);
        let begin = play.now;
        play.show(text, 1000);
        let still = play.looks.iter().rev().take_while(|look| look.still).last().unwrap();
        let waited = still.at.since(Moment::from_millis(begin)).as_millis();
        assert!(waited <= longest, "{text}: {waited} ms");
        play.show("", 300);
    }
}

#[test]
fn a_menu_that_lies_on_the_box_is_not_read() {
    let mut play = Play::known();
    for text in ["One line of the story,", "and one more of it,", "and the third one."] {
        play.type_text(text);
        play.show(text, 1000);
        play.show("", 200);
    }
    play.type_text("Then she opened the menu.");
    play.show("Then she opened the menu.", 1000);
    play.looks.clear();
    let mut menu = Sheet::new(900, 200, [20, 20, 20]);
    menu.write(LEFT, 70, "Somebody said this long ago", play.pen);
    menu.write(LEFT, 130, "and somebody else said that", play.pen);
    play.show_sheet(&menu, 4000);
    assert_eq!(play.said(), "", "an empty look says that the text has gone");
    assert!(play.looks.iter().all(Look::is_empty));
    play.show("Then she opened the menu.", 1000);
    assert_eq!(play.said(), "Then she opened the menu.~");
}

#[test]
fn a_sentence_of_long_words_is_said_all_the_same() {
    let mut play = Play::known();
    let text = "Extraordinary circumstances necessitate\nunconventional countermeasures.";
    play.type_text(text);
    play.show(text, 2000);
    assert_eq!(play.said(), text.replace('\n', " / ") + "~");
}

#[test]
fn a_blank_that_the_recogniser_loses_is_seen_in_the_ink() {
    let mut play = Play::known();
    play.networks.lose_blanks();
    play.show("Do you hear the bells?", 900);
    assert_eq!(play.said(), "Do you hear the bells?~");
}
