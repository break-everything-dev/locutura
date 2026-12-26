//! Profiles on the disk: readable, found again, and harmless whoever wrote them.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::fs;

use locutura_casting::{Profiles, StoreError};
use locutura_core::{
    AgeGroup, Area, Areas, Basis, Character, CharacterId, Fact, Gender, Profile, Pronunciation, Source,
    VoiceActing, VoiceChoice, Voices,
};
use tempfile::TempDir;

fn shelf() -> (TempDir, Profiles) {
    let folder = tempfile::tempdir().unwrap();
    let profiles = Profiles::in_folder(folder.path().join("profiles"));
    (folder, profiles)
}

fn titled(title: &str) -> Profile {
    Profile { title: title.into(), ..Profile::default() }
}

fn fact<T>(value: T, why: &str) -> Fact<T> {
    Fact { value, basis: Basis::Documented, why: why.into() }
}

fn choice(engine: &str, voice: &str, shift: f32) -> VoiceChoice {
    VoiceChoice { engine: engine.into(), voice: voice.into(), shift, pace: 1.05, chosen_by_player: false }
}

fn full() -> Profile {
    let mut voices = Voices::default();
    voices.give(choice("harp", "f01", 0.5));
    voices.give(choice("flute", "lena", 0.0));
    let mut narrator = Voices::default();
    narrator.give(choice("harp", "m07", 0.0));
    let minori = Character {
        id: CharacterId("minori".into()),
        name: "Minori".into(),
        aliases: vec!["白瀬 みのり".into()],
        gender: fact(Gender::Female, "VNDB lists it."),
        age: fact(AgeGroup::Teen, "VNDB gives the age as 17."),
        manner: vec![fact("quiet".into(), "VNDB lists ‘Quiet’."), fact("kind".into(), "VNDB lists ‘Kind’.")],
        weight: 80,
        voices,
    };
    Profile {
        id: String::new(),
        title: "Lantern Harbour: 灯の港".into(),
        programs: vec!["LanternHarbour.exe".into()],
        areas: Areas {
            text: Some(Area::new(0.1, 0.72, 0.8, 0.25).unwrap()),
            approved: true,
            ..Areas::default()
        },
        setting: Some(fact("Mystery, in present-day Japan.".into(), "Put together from what VNDB lists.")),
        voiced: Some(fact(VoiceActing::None, "No voices in the 2009 edition.")),
        narrator,
        told_by: Some(CharacterId("minori".into())),
        cast: vec![minori],
        words: vec![Pronunciation { word: "Shirase".into(), sounds: "shee-RAH-seh".into() }],
        sources: vec![Source {
            name: "VNDB".into(),
            address: "https://vndb.org/v900001".into(),
            licence: "ODbL".into(),
        }],
    }
}

#[test]
fn a_profile_comes_back_as_it_was_kept() {
    let (_folder, profiles) = shelf();
    let mut profile = full();
    profiles.save(&mut profile).unwrap();
    assert_eq!(profile.id, "lantern-harbour-灯の港");
    assert_eq!(profiles.load(&profile.id).unwrap(), profile);
}

#[test]
fn a_file_is_pleasant_to_read() {
    let (folder, profiles) = shelf();
    let mut profile = full();
    profiles.save(&mut profile).unwrap();
    let text = fs::read_to_string(folder.path().join("profiles/lantern-harbour-灯の港.toml")).unwrap();
    for line in [
        r#"title = "Lantern Harbour: 灯の港""#,
        "text = { left = 0.1, top = 0.72, width = 0.8, height = 0.25 }",
        "[[cast]]",
        r#"gender = { value = "female", basis = "documented", why = "VNDB lists it." }"#,
        r#"    { value = "quiet", basis = "documented", why = "VNDB lists ‘Quiet’." },"#,
        r#"    { engine = "harp", voice = "f01", shift = 0.5, pace = 1.05, chosen_by_player = false },"#,
    ] {
        assert!(text.lines().any(|known| known == line), "{line}\n is missing in\n{text}");
    }
    assert!(!text.contains("lantern-harbour-灯の港"), "the file repeats its name");
}

#[test]
fn games_of_the_same_title_get_files_of_their_own() {
    let (_folder, profiles) = shelf();
    let ids: Vec<String> = (0..3)
        .map(|_| {
            let mut profile = titled("Moonlit Garden");
            profiles.save(&mut profile).unwrap();
            profile.id
        })
        .collect();
    assert_eq!(ids, ["moonlit-garden", "moonlit-garden-2", "moonlit-garden-3"]);
}

#[test]
fn saving_again_replaces_the_file_and_leaves_no_crumbs() {
    let (folder, profiles) = shelf();
    let mut profile = titled("Moonlit Garden");
    profiles.save(&mut profile).unwrap();
    profile.title = "Moonlit Garden II".into();
    profiles.save(&mut profile).unwrap();
    assert_eq!(profile.id, "moonlit-garden");
    assert_eq!(profiles.load("moonlit-garden").unwrap().title, "Moonlit Garden II");
    assert_eq!(fs::read_dir(folder.path().join("profiles")).unwrap().count(), 1);
}

#[test]
fn a_broken_file_is_reported_and_never_written_over() {
    let (folder, profiles) = shelf();
    let mut good = titled("Moonlit Garden");
    profiles.save(&mut good).unwrap();
    let broken = folder.path().join("profiles/lost.toml");
    fs::write(&broken, "title = \"Lost\"\nprograms = 7\n").unwrap();

    let shelf = profiles.all().unwrap();
    assert_eq!(shelf.profiles.len(), 1);
    let report = shelf.broken[0].to_string();
    assert!(report.contains("lost.toml") && report.contains("Line 2"), "{report}");

    let mut intruder = Profile { id: "lost".into(), ..titled("Lost") };
    assert!(matches!(profiles.save(&mut intruder), Err(StoreError::Broken { .. })));
    assert!(fs::read_to_string(&broken).unwrap().contains("programs = 7"));
}

#[test]
fn a_file_that_somebody_put_there_by_hand_counts() {
    let (folder, profiles) = shelf();
    fs::create_dir_all(folder.path().join("profiles")).unwrap();
    let text = "title = \"Moonlit Garden\"\nfrom_the_future = { a = 1 }\n";
    fs::write(folder.path().join("profiles/Moonlit Garden (by Ada).toml"), text).unwrap();
    fs::write(folder.path().join("profiles/notes.txt"), "not a profile").unwrap();
    let shelf = profiles.all().unwrap();
    assert_eq!(shelf.profiles[0].id, "Moonlit Garden (by Ada)");
    assert!(shelf.broken.is_empty());
}

#[test]
fn an_id_never_leads_out_of_the_folder() {
    let (folder, profiles) = shelf();
    fs::write(folder.path().join("secret.toml"), "title = \"x\"").unwrap();
    for id in ["../secret", "..\\secret", "/etc/hostname", "c:x", ""] {
        assert!(matches!(profiles.load(id), Err(StoreError::BadName(_))), "{id}");
        assert!(matches!(profiles.delete(id), Err(StoreError::BadName(_))), "{id}");
    }
    let mut sly = Profile { id: "../secret".into(), ..titled("x") };
    assert!(matches!(profiles.save(&mut sly), Err(StoreError::BadName(_))));
}

#[test]
fn the_program_finds_its_profile_and_the_title_helps_out() {
    let (_folder, profiles) = shelf();
    for (title, program) in
        [("Moonlit Garden", "Garden.exe"), ("Lantern Harbour", "game.exe"), ("Ice", "game.exe")]
    {
        profiles.save(&mut Profile { programs: vec![program.into()], ..titled(title) }).unwrap();
    }
    let find = |program: &str, window: &str| profiles.find(program, window).unwrap().map(|found| found.title);
    assert_eq!(find("GARDEN.EXE", "Untitled").as_deref(), Some("Moonlit Garden"));
    assert_eq!(find("other.exe", "MOONLIT GARDEN – ver. 1.2").as_deref(), Some("Moonlit Garden"));
    // Half of all games are called game.exe.
    assert_eq!(find("game.exe", "Lantern Harbour").as_deref(), Some("Lantern Harbour"));
    assert_eq!(find("game.exe", "Something else"), None);
    assert_eq!(find("", ""), None);
}

#[test]
fn games_in_one_browser_or_emulator_are_told_apart() {
    let (_folder, profiles) = shelf();
    let find = |program: &str, window: &str| profiles.find(program, window).unwrap().map(|found| found.title);
    for (program, first, second) in [
        ("firefox.exe", "Moonlit Garden — Mozilla Firefox", "Lantern Harbour — Mozilla Firefox"),
        ("chromium-browser", "Moonlit Garden - Chromium", "Lantern Harbour - Chromium"),
        ("PPSSPPWindows64.exe", "PPSSPP v1.18 - MOONLIT GARDEN", "PPSSPP v1.18 - LANTERN HARBOUR"),
        ("BGI.exe", "Moonlit Garden", "Lantern Harbour"),
    ] {
        let mut one = Profile { programs: vec![program.into()], ..titled(first) };
        profiles.save(&mut one).unwrap();
        assert_eq!(find(program, first).as_deref(), Some(first), "{program}");
        assert_eq!(find(program, second), None, "{program}");
        profiles.delete(&one.id).unwrap();
    }
}

#[test]
fn a_profile_that_only_names_the_emulator_does_not_take_every_game() {
    let (_folder, profiles) = shelf();
    let find = |window: &str| profiles.find("retroarch.exe", window).unwrap().map(|found| found.title);
    profiles.save(&mut Profile { programs: vec!["retroarch.exe".into()], ..titled("RetroArch") }).unwrap();
    assert_eq!(find("RetroArch - Lantern Harbour"), None);
    assert_eq!(find("RetroArch").as_deref(), Some("RetroArch"));
    // A game may be called like the program that many games share.
    profiles.save(&mut Profile { programs: vec!["game.exe".into()], ..titled("Winter Game") }).unwrap();
    let found = profiles.find("game.exe", "Winter Game 1.2").unwrap();
    assert_eq!(found.map(|found| found.title).as_deref(), Some("Winter Game"));
}

#[test]
fn import_and_export_copy_the_file() {
    let (folder, profiles) = shelf();
    let mut profile = full();
    profiles.save(&mut profile).unwrap();
    let copy = folder.path().join("for a friend.toml");
    profiles.export(&profile.id, &copy).unwrap();
    let imported = profiles.import(&copy).unwrap();
    assert_eq!(imported.id, format!("{}-2", profile.id));
    assert_eq!(Profile { id: profile.id.clone(), ..imported }, profile);
}

#[test]
fn what_a_stranger_has_prepared_is_refused_with_a_reason() {
    let (folder, profiles) = shelf();
    let voice = |voice: &str| format!("narrator = [{{ engine = \"harp\", voice = \"{voice}\" }}]");
    for (what, text, reason) in [
        ("a voice that is a path", voice("../../secret"), "cannot be the name"),
        (
            "a source that is a program",
            "sources = [{ name = \"x\", address = \"file:///c:/evil.exe\" }]".into(),
            "page",
        ),
        ("a program with a folder", "programs = [\"c:/windows/x.exe\"]".into(), "without folders"),
        ("a command for the terminal", "title = \"\\u001b[2J\"".into(), "control characters"),
        ("a very long title", format!("title = \"{}\"", "x".repeat(5000)), "more than 200 letters"),
        ("too many people", "[[cast]]\nid = \"a\"\nname = \"a\"\n".repeat(1001), "at most 1000"),
        ("twins", "[[cast]]\nid = \"a\"\nname = \"a\"\n".repeat(2), "two characters with the id"),
        (
            "an area of nothing",
            "[areas]\ntext = { left = nan, top = 0, width = 1, height = 1 }".into(),
            "area",
        ),
        (
            "a voice from the cellar",
            "narrator = [{ engine = \"a\", voice = \"b\", shift = -99 }]".into(),
            "octave",
        ),
        ("a file without end", " ".repeat(3 * 1024 * 1024), "larger than"),
    ] {
        let file = folder.path().join("strange.toml");
        fs::write(&file, text).unwrap();
        let refusal = profiles.import(&file).expect_err(what).to_string();
        assert!(refusal.contains(reason), "{what}: {refusal}");
    }
    assert_eq!(profiles.all().unwrap().profiles, []);
}

#[test]
fn deleting_works_even_if_the_file_is_broken() {
    let (folder, profiles) = shelf();
    fs::create_dir_all(folder.path().join("profiles")).unwrap();
    fs::write(folder.path().join("profiles/lost.toml"), "{{{").unwrap();
    profiles.delete("lost").unwrap();
    assert!(matches!(profiles.delete("lost"), Err(StoreError::NoSuchProfile(_))));
}
