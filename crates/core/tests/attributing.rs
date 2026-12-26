//! Who says what, in all the ways in which games show it.

mod typist;

use locutura_core::{
    Area, Attribution, Character, CharacterId, Happening, Kind, Moment, PassageId, Profile, Reading, Speaker,
    Utterance,
};
use typist::{Eyes, Game, Page, follow};

/// A reader without eyes: takes texts, keeps the profile up to date.
#[derive(Default)]
struct Table {
    attribution: Attribution,
    profile: Profile,
    reading: Reading,
    passages: u64,
    newcomers: Vec<String>,
    proven: Vec<String>,
}

impl Table {
    fn with(cast: &[&str]) -> Self {
        let cast = cast.iter().map(|name| Character::named(name)).collect();
        Self { profile: Profile { cast, ..Profile::default() }, ..Self::default() }
    }

    fn take(&mut self, happening: &Happening) -> Vec<Utterance> {
        let attributed = self.attribution.attribute(happening, &self.profile, &self.reading);
        if let Some(newcomer) = attributed.newcomer {
            self.newcomers.push(newcomer.name.clone());
            self.profile.cast.push(newcomer);
        }
        self.proven.extend(attributed.proven.map(|somebody| somebody.0));
        attributed.utterances
    }

    /// A passage of clauses. A line feed at the end of one says that it stands on a line of its own.
    fn shows(&mut self, name: &str, clauses: &[&str]) -> Vec<(String, Kind, String)> {
        self.passages += 1;
        let passage = PassageId(self.passages);
        let name = (!name.is_empty()).then(|| name.to_owned());
        let mut said = self.take(&Happening::Began { passage, name });
        for clause in clauses {
            let text = clause.trim_end().to_owned();
            let ends_sentence = clause.ends_with(['.', '!', '?', '"', ')', '*', '」', '\n']);
            said.extend(self.take(&Happening::Clause {
                passage,
                text,
                ends_sentence,
                own_line: clause.ends_with('\n'),
                since: Moment::default(),
            }));
        }
        self.take(&Happening::Finished { passage });
        self.take(&Happening::Gone { passage });
        said.into_iter().map(|said| (who(&said.speaker), said.kind, said.text)).collect()
    }
}

fn who(speaker: &Speaker) -> String {
    match speaker {
        Speaker::Narrator => "narrator".to_owned(),
        Speaker::Character(id) => id.0.clone(),
    }
}

#[track_caller]
fn are(said: &[(String, Kind, String)], expected: &[(&str, Kind, &str)]) {
    let said: Vec<_> = said.iter().map(|(who, kind, text)| (who.as_str(), *kind, text.as_str())).collect();
    assert_eq!(said, expected);
}

use Kind::{Caption, Choice, Dialogue, Narration, Thought};

#[test]
fn a_name_plate_says_who_speaks_and_its_absence_that_somebody_tells() {
    let mut table = Table::with(&["Ada"]);
    are(&table.shows("ADA", &["Good morning."]), &[("ada", Dialogue, "Good morning.")]);
    are(&table.shows("", &["The rain had stopped."]), &[("narrator", Narration, "The rain had stopped.")]);
    assert_eq!(table.newcomers, [""; 0]);
}

#[test]
fn somebody_new_joins_the_cast_once() {
    let mut table = Table::default();
    are(&table.shows("Old Guard", &["Halt!"]), &[("old-guard", Dialogue, "Halt!")]);
    are(&table.shows("OId Guard", &["Who is there?"]), &[("old-guard", Dialogue, "Who is there?")]);
    are(&table.shows("Old Guard (whispering)", &["Go on."]), &[("old-guard", Dialogue, "Go on.")]);
    assert_eq!(table.newcomers, ["Old Guard"]);
}

#[test]
fn an_unknown_voice_stays_unknown() {
    let mut table = Table::with(&["Ada"]);
    table.profile.cast[0].aliases.push("???".into());
    are(&table.shows("???", &["Do not turn round."]), &[("unknown", Dialogue, "Do not turn round.")]);
    are(&table.shows("???", &["Good."]), &[("unknown", Dialogue, "Good.")]);
    assert_eq!(table.newcomers, ["???"]);
}

#[test]
fn quotation_marks_part_dialogue_from_narration() {
    let mut table = Table::with(&["Ada"]);
    are(
        &table.shows("Ada", &["\"Good morning.\"", "She sat down."]),
        &[("ada", Dialogue, "Good morning."), ("narrator", Narration, "She sat down.")],
    );
    are(
        &table.shows("", &["\"Good morning,\" somebody said,", "\"and good night.\""]),
        &[
            ("narrator", Dialogue, "Good morning,"),
            ("narrator", Narration, "somebody said,"),
            ("narrator", Dialogue, "and good night."),
        ],
    );
}

#[test]
fn who_quotes_a_sign_goes_on_speaking_if_the_game_does_without_quotation_marks() {
    let mut table = Table::with(&["Ada"]);
    table.shows("Ada", &["Look at that."]);
    let said = table.shows("Ada", &["\"Keep out,\" it says."]);
    are(&said, &[("ada", Dialogue, "\"Keep out,\" it says.")]);
}

#[test]
fn a_mark_that_comes_late_still_closes_the_quotation() {
    let mut table = Table::default();
    let said = table.shows("", &["\"Go away.", "\"", "He left."]);
    are(&said, &[("narrator", Dialogue, "Go away."), ("narrator", Narration, "He left.")]);
}

#[test]
fn the_hero_tells_the_story_and_says_what_has_no_name() {
    let mut table = Table::with(&["Ada"]);
    table.profile.told_by = Some(CharacterId("ada".into()));
    are(
        &table.shows("", &["I opened the door.", "\"Hello?\""]),
        &[("ada", Narration, "I opened the door."), ("ada", Dialogue, "Hello?")],
    );
    table.profile.told_by = Some(CharacterId("nobody".into()));
    are(&table.shows("", &["I waited."]), &[("narrator", Narration, "I waited.")]);
}

#[test]
fn thoughts_and_remarks() {
    let mut table = Table::with(&["Ada"]);
    are(&table.shows("Ada", &["(What does he want?)"]), &[("ada", Thought, "What does he want?")]);
    are(
        &table.shows("Ada", &["*sighs* If you say so."]),
        &[("narrator", Narration, "sighs"), ("ada", Dialogue, "If you say so.")],
    );
}

#[test]
fn options_are_choices_and_keep_their_numbers() {
    let mut table = Table::default();
    are(
        &table.shows("", &["1. Go left\n", "2. Go right"]),
        &[("narrator", Choice, "1. Go left"), ("narrator", Choice, "2. Go right")],
    );
    are(
        &table.shows("", &["> Go left\n", "> Go right"]),
        &[("narrator", Choice, "Go left"), ("narrator", Choice, "Go right")],
    );
}

#[test]
fn a_known_name_in_the_text_is_not_read_out() {
    let mut table = Table::with(&["Ada", "Dr. Okoro"]);
    are(&table.shows("", &["Ada: Good morning."]), &[("ada", Dialogue, "Good morning.")]);
    are(&table.shows("", &["[Ada] Good morning."]), &[("ada", Dialogue, "Good morning.")]);
    are(&table.shows("", &["Ada「Good morning.」"]), &[("ada", Dialogue, "Good morning.")]);
    are(&table.shows("", &["Dr. Okoro\n", "Good morning."]), &[("dr-okoro", Dialogue, "Good morning.")]);
    are(&table.shows("", &["Dr. Okoro:", "Good morning."]), &[("dr-okoro", Dialogue, "Good morning.")]);
}

#[test]
fn an_unknown_name_in_the_text_is_believed_once_it_is_a_habit() {
    let mut table = Table::default();
    are(&table.shows("", &["Ada: Good morning."]), &[("narrator", Narration, "Ada: Good morning.")]);
    are(&table.shows("", &["The door closed."]), &[("narrator", Narration, "The door closed.")]);
    are(&table.shows("", &["Ada: Who was that?"]), &[("ada", Dialogue, "Who was that?")]);
    are(&table.shows("", &["Guard: Me."]), &[("guard", Dialogue, "Me.")]);
    are(&table.shows("", &["Note: Bring water."]), &[("narrator", Narration, "Note: Bring water.")]);
    assert_eq!(table.newcomers, ["Ada", "Guard"]);
}

#[test]
fn each_line_of_a_script_on_one_page_has_its_speaker() {
    let mut table = Table::with(&["Ada", "Ben"]);
    are(
        &table.shows("", &["Ada: Is it you?", "I heard steps.", "Ben: Who else?"]),
        &[
            ("ada", Dialogue, "Is it you?"),
            ("ada", Dialogue, "I heard steps."),
            ("ben", Dialogue, "Who else?"),
        ],
    );
}

#[test]
fn names_are_said_when_the_speaker_changes() {
    let mut table = Table::with(&["Ada"]);
    table.reading.names = true;
    are(
        &table.shows("ADA", &["Yes.", "No."]),
        &[("narrator", Caption, "Ada"), ("ada", Dialogue, "Yes."), ("ada", Dialogue, "No.")],
    );
    are(&table.shows("Ada", &["Maybe."]), &[("ada", Dialogue, "Maybe.")]);
    are(
        &table.shows("???", &["Never."]),
        &[("narrator", Caption, "Unknown"), ("unknown", Dialogue, "Never.")],
    );
}

#[test]
fn what_cannot_be_spoken_is_no_utterance() {
    let mut table = Table::with(&["Ada"]);
    are(&table.shows("Ada", &["..."]), &[]);
    are(&table.shows("Ada", &["!?"]), &[]);
    are(&table.shows("Ada", &["♪ La la la~ ♪"]), &[("ada", Dialogue, "La la la")]);
    are(&table.shows("Ada", &["NOT NOW!!!"]), &[("ada", Dialogue, "Not now!")]);
}

#[test]
fn a_line_without_words_is_told_to_those_who_look() {
    let mut attribution = Attribution::default();
    let profile = Profile::default();
    let reading = Reading::default();
    let passage = PassageId(1);
    let since = Moment::default();
    let mut happens = |happening| attribution.attribute(&happening, &profile, &reading);
    happens(Happening::Began { passage, name: Some("Ada".to_owned()) });
    let dots =
        Happening::Clause { passage, text: "…".to_owned(), ends_sentence: true, own_line: false, since };
    let attributed = happens(dots.clone());
    let unspoken = attributed.unspoken.unwrap();
    assert_eq!((unspoken.text.as_str(), unspoken.kind, attributed.utterances.len()), ("…", Dialogue, 0));
    assert_eq!(happens(dots).unspoken, None, "not at the end of a text");
}

/// All the way from typed letters to speakers, in a game that writes names above the text.
#[test]
fn a_name_above_the_text_is_found_while_the_game_is_typing() {
    let page = |text: &str| Page { text: text.to_owned(), ..Page::default() };
    let pages = [
        page("Ada\nGood morning, Ben. Did you sleep well?"),
        page("Ben\nNo."),
        page("The kettle whistled, and nobody moved."),
        page("Ada\nI thought so."),
    ];
    let mut table = Table::with(&["Ada", "Ben"]);
    let looks = Game::default().perform(&pages).looks(Eyes { misread: 0.02, ..Eyes::PERFECT }, 5);
    let said: Vec<_> = follow(&looks).iter().flat_map(|said| table.take(&said.happening)).collect();
    let said: Vec<_> = said.into_iter().map(|said| (who(&said.speaker), said.kind, said.text)).collect();
    are(
        &said,
        &[
            ("ada", Dialogue, "Good morning, Ben."),
            ("ada", Dialogue, "Did you sleep well?"),
            ("ben", Dialogue, "No."),
            ("narrator", Narration, "The kettle whistled,"),
            ("narrator", Narration, "and nobody moved."),
            ("ada", Dialogue, "I thought so."),
        ],
    );
}

/// A game of which it is known where the names stand.
fn table_with_plate() -> Table {
    let mut table = Table::default();
    table.profile.areas.name = Area::new(0.1, 0.6, 0.2, 0.1).ok();
    table
}

#[test]
fn somebody_on_the_plate_is_somebody_at_once_and_a_line_that_stands_apart_only_the_second_time() {
    let mut table = table_with_plate();
    table.shows("Mr. Harrow", &["Good morning."]);
    assert_eq!(table.proven, ["mr-harrow"]);

    let mut table = Table::default();
    are(&table.shows("Empty Slot", &["One and two."]), &[("empty-slot", Dialogue, "One and two.")]);
    table.shows("Tamsin", &["Both, I suppose."]);
    assert_eq!(table.proven, [""; 0]);
    table.shows("Tamsin", &["My name is Tamsin."]);
    assert_eq!(
        (table.proven.join(" "), table.newcomers.join(" ")),
        ("tamsin".into(), "Empty Slot Tamsin".into())
    );
}

#[test]
fn a_sentence_where_names_stand_is_told_and_not_given_a_voice() {
    for mut table in [Table::default(), table_with_plate()] {
        let sentence = "That was the first thing she ever said to me";
        let said = table.shows(sentence, &["I still think of it."]);
        are(&said, &[("narrator", Narration, sentence), ("narrator", Narration, "I still think of it.")]);
        are(
            &table.shows("1 1", &["The stairs are steep."]),
            &[("narrator", Narration, "The stairs are steep.")],
        );
        assert_eq!(table.newcomers, [""; 0]);
    }
}

#[test]
fn an_unusual_name_needs_a_plate_and_a_second_line() {
    let mut table = table_with_plate();
    table.shows("Voice from the radio", &["Good evening."]);
    assert_eq!(table.proven, [""; 0]);
    table.shows("Voice from the radio", &["Good night."]);
    assert_eq!(table.proven, ["voice-from-the-radio"]);
}
