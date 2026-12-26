//! *The Lantern House*, a game that does not exist: its cast, its lines, and the voices for it.

use locutura_core::{
    Accent, AgeGroup, Area, Areas, Basis, Character, CharacterId, Fact, Gender, Kind, Profile, Pronunciation,
    Source, VoiceActing, VoiceCard, VoiceChoice, Voices,
};
use locutura_protocol::{Download, EngineEntry, FoundGame, Host, SpokenLine, Target};

/// How things stand when the pretend reader starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scene {
    /// Everything is set up, and somebody is in the middle of a line.
    #[default]
    Playing,
    /// Nothing has ever been set up.
    Fresh,
    /// A game is being read, but nobody knows where its text is.
    Unmarked,
}

impl Scene {
    /// By its name in a test. Everything that is not known is `Playing`.
    pub fn named(name: &str) -> Self {
        match name {
            "fresh" => Self::Fresh,
            "unmarked" => Self::Unmarked,
            _ => Self::Playing,
        }
    }
}

/// The best engine.
pub const HALL: &str = "hall";
const CHAMBER: &str = "chamber";
/// The id of the game's profile.
pub const GAME: &str = "the-lantern-house";

/// The picture of the game: our own painting, with the line that is spoken at the start.
pub const PICTURE: &[u8] = include_bytes!("scene.png");

/// Who says what. The story goes round and round.
pub const LINES: [(&str, Kind, &str); 9] = [
    (
        "mirelle",
        Kind::Dialogue,
        "You came back. I had almost stopped counting the evenings, and the lamps with them.",
    ),
    ("", Kind::Narration, "Rain drums on the harbour roofs. Somewhere below, a rope is creaking."),
    ("tobias", Kind::Dialogue, "I told you I would! Well, I told the cat. It amounts to the same thing."),
    ("mirelle", Kind::Thought, "He has grown. When did he have the time to grow?"),
    ("", Kind::Sound, "CRASH!"),
    ("quill", Kind::Dialogue, "Nobody move. That was the east window, and I have only just swept."),
    (
        "casimir",
        Kind::Dialogue,
        "The harbour master regrets the hour, the mud, and what he is about to tell you.",
    ),
    ("wick", Kind::Dialogue, "Oh! Oh, is it bad news? I love news!"),
    ("", Kind::Caption, "Chapter Two: The Lamp That Would Not Go Out"),
];

/// A line as the reader reports it.
pub fn line(who: &str, kind: Kind, text: &str) -> SpokenLine {
    let somebody = cast().into_iter().find(|one| one.id.0 == who);
    SpokenLine {
        who: somebody.map(|one| one.name).unwrap_or_default(),
        character: (!who.is_empty()).then(|| who.to_owned()),
        kind,
        text: text.to_owned(),
    }
}

/// The windows on the pretend desktop.
pub fn targets() -> Vec<Target> {
    let target = |id, title: &str, program: &str| Target {
        id,
        title: title.into(),
        program: program.into(),
        process: id as u32 + 400,
    };
    vec![
        target(11, "The Lantern House", "lantern-house.exe"),
        target(12, "Harbour Notes", "notes.exe"),
        target(13, "Music", "player.exe"),
    ]
}

/// Where the painting has its text.
pub fn areas() -> Areas {
    Areas {
        text: Area::new(0.0875, 0.742, 0.825, 0.2).ok(),
        name: Area::new(0.08, 0.664, 0.225, 0.069).ok(),
        ..Areas::default()
    }
}

/// Everything that is known about the game.
pub fn profile() -> Profile {
    Profile {
        id: GAME.into(),
        title: "The Lantern House".into(),
        programs: vec!["lantern-house.exe".into()],
        areas: Areas { approved: true, ..areas() },
        setting: Some(Fact {
            value: "A rainy harbour town around 1900. A lamplighter keeps a light burning that somebody else would \
                    rather see go out."
                .into(),
            basis: Basis::Documented,
            why: "The description of the game on example.org.".into(),
        }),
        voiced: Some(Fact {
            value: VoiceActing::None,
            basis: Basis::Documented,
            why: "example.org lists the game as “not voiced”.".into(),
        }),
        narrator: vec![voice("rowan", false)].into(),
        told_by: None,
        cast: cast(),
        words: vec![
            Pronunciation { word: "Mirelle".into(), sounds: "mih-REL".into() },
            Pronunciation { word: "Quay".into(), sounds: "key".into() },
        ],
        sources: vec![Source {
            name: "Example Database of Games".into(),
            address: "https://example.org/games/lantern-house".into(),
            licence: "CC BY 4.0".into(),
        }],
    }
}

/// Another game, so that there is something to choose from.
pub fn other_profile() -> Profile {
    Profile {
        id: "paper-moons".into(),
        title: "Paper Moons".into(),
        narrator: vec![voice("alba", false)].into(),
        ..Profile::default()
    }
}

fn cast() -> Vec<Character> {
    use AgeGroup::{Child, Middle, Old, Teen, Young};
    use Basis::{Default, Documented, Inferred, Player};
    let database = "The character list on example.org.";
    let mut mirelle = character("mirelle", "Mirelle Ashdown", 90, (Gender::Female, Documented, database));
    mirelle.age = fact(Young, Inferred, "She is called “the youngest lamplighter in forty years”.");
    mirelle.manner = vec![
        fact("soft-spoken".to_owned(), Documented, database),
        fact("a little tired".to_owned(), Player, "You have said so."),
    ];
    mirelle.aliases = vec!["Mira".into(), "Miss Ashdown".into()];
    mirelle.voices.give(voice("isla", true));

    let mut tobias = character("tobias", "Tobias Renn", 70, (Gender::Male, Documented, database));
    tobias.age = fact(Teen, Documented, database);
    tobias.manner = vec![fact("energetic".to_owned(), Inferred, "He shouts in most of his lines.")];
    tobias.voices.give(voice("finn", false));

    let mut quill = character("quill", "Dr. Ottoline Quill", 45, (Gender::Female, Documented, database));
    quill.age = fact(Old, Documented, database);
    quill.voices.give(voice("agnes", false));

    let mut casimir =
        character("casimir", "Casimir Vane", 30, (Gender::Male, Inferred, "Others say “he” of him."));
    casimir.age = fact(Middle, Default, "");
    casimir.voices.give(voice("hugo", false));

    let mut wick = character("wick", "Wick", 22, (Gender::Unknown, Default, ""));
    wick.age = fact(Child, Inferred, "Everybody calls Wick “little one”.");
    wick.voices.give(voice("pip", false));

    let below = character("below", "The Voice Below", 4, (Gender::Unknown, Default, ""));
    vec![mirelle, tobias, quill, casimir, wick, below]
}

fn character(id: &str, name: &str, weight: u32, gender: (Gender, Basis, &str)) -> Character {
    Character {
        id: CharacterId(id.into()),
        name: name.into(),
        aliases: Vec::new(),
        gender: fact(gender.0, gender.1, gender.2),
        age: Fact::default(),
        manner: Vec::new(),
        weight,
        voices: Voices::default(),
    }
}

fn fact<T>(value: T, basis: Basis, why: &str) -> Fact<T> {
    Fact { value, basis, why: why.into() }
}

/// A voice of the best engine.
pub fn voice(id: &str, chosen_by_player: bool) -> VoiceChoice {
    VoiceChoice { engine: HALL.into(), voice: id.into(), shift: 0.0, pace: 1.0, chosen_by_player }
}

/// The voices of an engine.
pub fn voices(engine: &str) -> Vec<VoiceCard> {
    use AgeGroup::{Child, Middle, Old, Teen, Young};
    use Gender::{Female, Male, Unknown};
    let all = [
        ("isla", Female, Young, "en-GB", 0.95),
        ("rowan", Male, Middle, "en-GB", 0.94),
        ("finn", Male, Teen, "en-IE", 0.9),
        ("agnes", Female, Old, "en-GB", 0.89),
        ("hugo", Male, Middle, "en-GB", 0.88),
        ("pip", Unknown, Child, "en-US", 0.84),
        ("alba", Female, Middle, "en-SCT", 0.83),
        ("noor", Female, Young, "en-IN", 0.82),
        ("silas", Male, Old, "en-US", 0.8),
        ("wren", Female, Teen, "en-AU", 0.79),
        ("otis", Male, Young, "en-US", 0.77),
        ("maud", Female, Old, "en-US", 0.7),
    ];
    let several = if engine == HALL { all.len() } else { 4 };
    let card = |(id, gender, age, accent, quality): (&str, _, _, &str, f32)| VoiceCard {
        id: id.into(),
        name: crate::model::words::capital(id),
        gender,
        age,
        accent: Accent(accent.into()),
        pitch_hz: 180.0,
        liveliness: 3.0,
        brightness: 0.5,
        pace: 1.0,
        quality,
        alike: Vec::new(),
    };
    all.into_iter().take(several).map(card).collect()
}

/// Who could speak.
pub fn engines(ready: bool) -> Vec<EngineEntry> {
    let engine = |id: &str, name: &str, summary: &str, ready: bool| EngineEntry {
        id: id.into(),
        name: name.into(),
        summary: summary.into(),
        ready,
        needs: (!ready).then(|| format!("{id}-voices")),
    };
    vec![
        engine(
            HALL,
            "Hall",
            "Rich voices with a melody of their own. For computers of the last ten years.",
            ready,
        ),
        engine(CHAMBER, "Chamber", "Small and quick. Speaks on any computer, a little more plainly.", false),
    ]
}

/// What could be fetched.
pub fn downloads(here: bool) -> Vec<Download> {
    let download = |id: &str, name: &str, purpose: &str, bytes, licence: &str, here, essential| Download {
        id: id.into(),
        name: name.into(),
        purpose: purpose.into(),
        from: "models.example.org".into(),
        bytes,
        licence: licence.into(),
        here,
        essential,
        // As in the download for players: what reads the letters comes with the program.
        shipped: here && essential,
    };
    vec![
        download(
            "eyes",
            "Reading",
            "Recognises the letters in the text box.",
            12_400_000,
            "Apache 2.0",
            here,
            true,
        ),
        download(
            "hall-voices",
            "Hall, 12 voices",
            "Voices for the engine Hall.",
            92_300_000,
            "Apache 2.0",
            here,
            false,
        ),
        download(
            "chamber-voices",
            "Chamber, 4 voices",
            "Voices for the engine Chamber.",
            24_800_000,
            "MIT",
            false,
            false,
        ),
        download(
            "names",
            "Pronunciation of names",
            "Says foreign names as their owners do.",
            7_100_000,
            "CC BY 4.0, from the Example Lexicon",
            false,
            false,
        ),
    ]
}

/// Whom the pretend reader would contact.
pub fn hosts() -> Vec<Host> {
    let host = |name: &str, purpose: &str| Host { name: name.into(), purpose: purpose.into() };
    vec![
        host("models.example.org", "Voices and everything else on the page Voices, when you press Fetch."),
        host("api.example.org", "Who is in a game and how they sound, when you look a game up."),
    ]
}

/// Games with that title.
pub fn games(title: &str) -> Vec<FoundGame> {
    if title.to_lowercase().contains("nothing") {
        return Vec::new();
    }
    let game = |key: &str, title: &str, year| FoundGame {
        key: key.into(),
        title: title.into(),
        year,
        source: "Example Database of Games".into(),
    };
    vec![
        game("example:1", "The Lantern House", Some(2019)),
        game("example:2", "The Lantern House: Low Tide", Some(2022)),
        game("example:3", "Lantern Season", None),
    ]
}
