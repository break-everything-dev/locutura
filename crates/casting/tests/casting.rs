//! Who gets which voice. The engine and its sixty voices are invented.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

mod common;

use std::collections::{HashMap, HashSet};

use common::sixty_voices;
use locutura_casting::{Wish, cast, recast, weight, welcome};
use locutura_core::{
    AgeGroup, Basis, Character, CharacterId, Fact, Gender, Profile, VoiceCard, VoiceChoice, Voices, Wanted,
};

const HARP: &str = "harp";

fn fact<T>(value: T) -> Fact<T> {
    Fact { value, basis: Basis::Documented, why: "A source says so.".into() }
}

fn somebody(id: &str, gender: Gender, age: AgeGroup, manner: &[&str], weight: u32) -> Character {
    Character {
        id: CharacterId(id.into()),
        name: id.into(),
        aliases: Vec::new(),
        gender: fact(gender),
        age: fact(age),
        manner: manner.iter().map(|&word| fact(word.to_owned())).collect(),
        weight,
        voices: Voices::default(),
    }
}

fn woman(id: &str, manner: &[&str], weight: u32) -> Character {
    somebody(id, Gender::Female, AgeGroup::Young, manner, weight)
}

fn of(cast: Vec<Character>) -> Profile {
    Profile { cast, ..Profile::default() }
}

fn ensemble() -> Profile {
    of(vec![
        woman("mira", &["cheerful", "energetic"], weight::MAIN),
        woman("ada", &["cold", "stoic"], weight::MAIN),
        somebody("tomas", Gender::Male, AgeGroup::Teen, &["shy"], weight::PROTAGONIST),
        somebody("orlo", Gender::Male, AgeGroup::Old, &["gruff"], weight::SIDE),
        somebody("pip", Gender::Male, AgeGroup::Child, &["playful"], weight::SIDE),
        somebody("guard", Gender::Male, AgeGroup::Middle, &[], weight::MINOR),
    ])
}

fn choice<'a>(profile: &'a Profile, id: &str) -> &'a VoiceChoice {
    let somebody = profile.cast.iter().find(|somebody| somebody.id.0 == id).unwrap();
    somebody.voices.on(HARP).unwrap()
}

fn card<'a>(cards: &'a [VoiceCard], choice: &VoiceChoice) -> &'a VoiceCard {
    cards.iter().find(|card| card.id == choice.voice).unwrap()
}

fn choices(profile: &Profile) -> HashMap<String, VoiceChoice> {
    profile.cast.iter().map(|one| (one.id.0.clone(), one.voices.on(HARP).unwrap().clone())).collect()
}

#[test]
fn everybody_gets_a_voice_that_suits_them() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    assert!(cast(&mut profile, HARP, &cards));
    for (id, gender) in
        [("mira", Gender::Female), ("ada", Gender::Female), ("tomas", Gender::Male), ("orlo", Gender::Male)]
    {
        assert_eq!(card(&cards, choice(&profile, id)).gender, gender, "{id}");
    }
    let (mira, ada) = (card(&cards, choice(&profile, "mira")), card(&cards, choice(&profile, "ada")));
    assert!(mira.liveliness > ada.liveliness + 1.0, "the cheerful one is livelier than the cold one");
    assert!(mira.pitch_hz > ada.pitch_hz);
    assert_eq!(card(&cards, choice(&profile, "orlo")).age, AgeGroup::Old);
}

#[test]
fn children_are_played_by_bright_womens_voices_with_a_small_shift() {
    let cards: Vec<_> = sixty_voices().into_iter().filter(|card| card.age != AgeGroup::Child).collect();
    let mut profile = ensemble();
    cast(&mut profile, HARP, &cards);
    let pip = choice(&profile, "pip");
    assert_eq!(card(&cards, pip).gender, Gender::Female);
    assert!(card(&cards, pip).pitch_hz > 200.0);
    assert!((0.5..=3.0).contains(&pip.shift), "{}", pip.shift);
}

#[test]
fn nobody_is_moved_far() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    for somebody in &profile.cast {
        let choice = somebody.voices.on(HARP).unwrap();
        let most = if somebody.age.value == AgeGroup::Child { 3.0 } else { 1.5 };
        assert!(choice.shift.abs() <= most && (0.85..=1.2).contains(&choice.pace), "{choice:?}");
    }
}

#[test]
fn the_narrator_is_calm_clear_and_like_nobody_else() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    let narrator = profile.narrator.on(HARP).unwrap();
    assert!(card(&cards, narrator).quality > 0.75);
    assert!(card(&cards, narrator).liveliness < 5.0);
    assert!(profile.cast.iter().all(|one| one.voices.on(HARP).unwrap().voice != narrator.voice));
}

#[test]
fn the_same_profile_is_cast_the_same_everywhere() {
    let (cards, mut one, mut other) = (sixty_voices(), ensemble(), ensemble());
    let mut shuffled = cards.clone();
    shuffled.reverse();
    shuffled.swap(3, 40);
    other.cast.reverse();
    cast(&mut one, HARP, &cards);
    cast(&mut other, HARP, &shuffled);
    assert_eq!(choices(&one), choices(&other));
    assert_eq!(one.narrator, other.narrator);
}

#[test]
fn a_newcomer_does_not_reshuffle_the_others() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    let before = choices(&profile);
    profile.cast.insert(0, woman("zelda", &["loud"], weight::PROTAGONIST));
    cast(&mut profile, HARP, &cards);
    let after = choices(&profile);
    assert!(before.iter().all(|(id, choice)| after[id] == *choice));
    assert!(!cast(&mut profile, HARP, &cards), "nothing is left to be done");
}

#[test]
fn people_who_matter_never_share_and_those_who_hardly_appear_do() {
    let cards = sixty_voices();
    let women = cards.iter().filter(|card| card.gender == Gender::Female).count();
    let mut people: Vec<_> = (0..12).map(|n| woman(&format!("main-{n}"), &[], weight::MAIN)).collect();
    people.extend((0..60).map(|n| woman(&format!("minor-{n}"), &[], weight::MINOR)));
    let mut profile = of(people);
    cast(&mut profile, HARP, &cards);

    let mut users: HashMap<&str, Vec<(&str, f32)>> = HashMap::new();
    for one in &profile.cast {
        let choice = one.voices.on(HARP).unwrap();
        assert_eq!(card(&cards, choice).gender, Gender::Female, "sharing is better than a man's voice");
        users.entry(&choice.voice).or_default().push((&one.id.0, choice.shift));
    }
    for (voice, users) in &users {
        let important = users.iter().any(|(id, _)| id.starts_with("main"));
        assert!(!important || users.len() == 1, "{voice} is shared by {users:?}");
        assert!(users.len() <= 60_usize.div_ceil(women - 12) + 2, "{voice} is worn out: {users:?}");
    }
}

#[test]
fn whoever_shares_a_voice_differs_in_pitch() {
    let one_voice = &sixty_voices()[..1];
    let mut profile = of(vec![woman("ada", &[], weight::MINOR), woman("bea", &[], weight::MINOR)]);
    cast(&mut profile, HARP, one_voice);
    let (ada, bea) = (choice(&profile, "ada"), choice(&profile, "bea"));
    assert_eq!(ada.voice, bea.voice);
    assert!((ada.shift - bea.shift).abs() >= 1.0, "{} and {}", ada.shift, bea.shift);
}

#[test]
fn the_players_choice_survives_everything() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    let own = VoiceChoice {
        engine: HARP.into(),
        voice: "a voice that is not installed".into(),
        shift: -1.0,
        pace: 1.1,
        chosen_by_player: true,
    };
    profile.cast[0].voices.give(own.clone());
    cast(&mut profile, HARP, &cards);
    assert_eq!(profile.cast[0].voices.on(HARP), Some(&own));
}

#[test]
fn going_back_to_an_engine_brings_the_old_voices_back() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    let before = choices(&profile);
    cast(&mut profile, "flute", &cards[10..50]);
    assert!(profile.cast.iter().all(|one| one.voices.on("flute").is_some()));
    assert!(!cast(&mut profile, HARP, &cards));
    assert_eq!(choices(&profile), before);
}

#[test]
fn a_voice_that_the_engine_has_lost_is_replaced() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    let lost = choice(&profile, "mira").voice.clone();
    let before = choices(&profile);
    let left: Vec<_> = cards.into_iter().filter(|card| card.id != lost).collect();
    assert!(cast(&mut profile, HARP, &left));
    assert_ne!(choice(&profile, "mira").voice, lost);
    assert_eq!(choice(&profile, "ada"), &before["ada"]);
}

#[test]
fn an_engine_without_voices_changes_nothing() {
    let mut profile = ensemble();
    assert!(!cast(&mut profile, HARP, &[]));
    assert_eq!(profile, ensemble());
}

/// Somebody of whom only the name is known, as the reading of a name plate brings them along.
fn stranger(id: &str, name: &str) -> Character {
    Character {
        name: name.into(),
        gender: Fact::default(),
        age: Fact::default(),
        ..somebody(id, Gender::Unknown, AgeGroup::Young, &[], 0)
    }
}

#[test]
fn whoever_turns_up_gets_a_voice_at_once() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    cast(&mut profile, HARP, &cards);
    let before = choices(&profile);
    assert!(welcome(&mut profile, stranger("hanako", "Hanako"), HARP, &cards));
    let hanako = profile.cast.last().unwrap();
    assert_eq!((hanako.gender.value, hanako.gender.basis), (Gender::Female, Basis::Inferred));
    assert_eq!(card(&cards, choice(&profile, "hanako")).gender, Gender::Female);
    assert!(before.iter().all(|(id, choice)| choices(&profile)[id] == *choice));
    assert!(!welcome(&mut profile, stranger("hanako", "Hanako"), HARP, &cards), "she is there already");
    assert_eq!(profile.cast.len(), 7);
}

#[test]
fn what_is_known_about_a_newcomer_is_not_guessed_again() {
    let mut profile = ensemble();
    let hanako = somebody("hanako", Gender::Male, AgeGroup::Old, &[], 0);
    welcome(&mut profile, hanako, HARP, &sixty_voices());
    assert_eq!(profile.cast.last().unwrap().gender.value, Gender::Male);
}

#[test]
fn whom_nobody_can_place_stands_apart() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    welcome(&mut profile, stranger("xeltharion", "Xeltharion"), HARP, &cards);
    let voices: HashSet<_> = choices(&profile).into_values().map(|choice| choice.voice).collect();
    assert_eq!(voices.len(), profile.cast.len());
    assert_eq!(profile.cast.last().unwrap().gender.basis, Basis::Default);
}

#[test]
fn a_mask_does_not_give_away_who_is_behind_it() {
    let (cards, mut profile) = (sixty_voices(), ensemble());
    welcome(&mut profile, stranger("unknown", "？？？？"), HARP, &cards);
    let masked = card(&cards, choice(&profile, "unknown"));
    assert!((140.0..180.0).contains(&masked.pitch_hz), "between a man's and a woman's: {}", masked.pitch_hz);
    assert_eq!(profile.cast.last().unwrap().name, "???");
}

#[test]
fn a_plate_that_is_misread_for_hours_does_not_fill_the_disk() {
    let mut profile = of((0..1000).map(|n| woman(&format!("w{n}"), &[], 1)).collect());
    assert!(!welcome(&mut profile, stranger("one-more", "One More"), HARP, &sixty_voices()));
    assert_eq!(profile.cast.len(), 1000);
}

#[test]
fn every_conclusion_has_a_reason() {
    let wish = Wish::of(&woman("ada", &["gruff"], 10));
    assert_eq!(
        wish.reasons,
        [
            "A woman's voice: A source says so.",
            "Like a young adult: A source says so.",
            "Lower and darker for ‘gruff’: A source says so.",
        ]
    );
}

#[test]
fn several_words_for_the_same_thing_do_not_add_up_to_a_caricature() {
    let once = Wish::of(&woman("a", &["gruff"], 10));
    let thrice = Wish::of(&woman("a", &["gruff", "grumpy", "gloomy"], 10));
    assert!(thrice.pitch < once.pitch && thrice.pitch > 2.5 * once.pitch, "{} {}", once.pitch, thrice.pitch);
}

fn recast_as(
    profile: &mut Profile,
    who: Option<&str>,
    wanted: Wanted,
    unwanted: &mut Vec<String>,
) -> VoiceCard {
    let (id, cards) = (who.map(|id| CharacterId(id.to_owned())), sixty_voices());
    assert!(recast(profile, id.as_ref(), wanted, "harp", &cards, unwanted));
    let voices = who.map_or(&profile.narrator, |id| {
        &profile.cast.iter().find(|somebody| somebody.id.0 == id).unwrap().voices
    });
    card(&cards, voices.on("harp").unwrap()).clone()
}

#[test]
fn whoever_asks_for_another_voice_hears_a_new_one_each_time() {
    let mut profile = of(vec![woman("ada", &["quiet"], 80), woman("mia", &["lively"], 40)]);
    cast(&mut profile, "harp", &sixty_voices());
    let mia = choice(&profile, "mia").clone();
    let first = choice(&profile, "ada").voice.clone();
    let mut heard = vec![first];
    let mut unwanted = Vec::new();
    for _ in 0..10 {
        let card = recast_as(&mut profile, Some("ada"), Wanted::Another, &mut unwanted);
        assert_eq!(card.gender, Gender::Female);
        assert!(!heard.contains(&card.id), "{} again", card.id);
        heard.push(card.id);
    }
    assert_eq!(choice(&profile, "mia"), &mia, "nobody else changes");
}

#[test]
fn when_all_voices_have_been_heard_it_begins_anew() {
    let mut profile = of(vec![woman("ada", &[], 80)]);
    cast(&mut profile, "harp", &sixty_voices());
    let mut unwanted = Vec::new();
    for _ in 0..80 {
        let before = choice(&profile, "ada").voice.clone();
        let card = recast_as(&mut profile, Some("ada"), Wanted::Another, &mut unwanted);
        assert_eq!(card.gender, Gender::Female);
        assert_ne!(card.id, before);
    }
}

#[test]
fn what_the_player_says_about_a_voice_becomes_a_fact() {
    let mut profile = of(vec![woman("sam", &[], 80)]);
    cast(&mut profile, "harp", &sixty_voices());
    let mut unwanted = Vec::new();
    assert_eq!(recast_as(&mut profile, Some("sam"), Wanted::Man, &mut unwanted).gender, Gender::Male);
    recast_as(&mut profile, Some("sam"), Wanted::Older, &mut unwanted);
    let sam = &profile.cast[0];
    assert_eq!((sam.gender.value, sam.gender.basis), (Gender::Male, Basis::Player));
    assert_eq!((sam.age.value, sam.age.basis), (AgeGroup::Middle, Basis::Player));
}

#[test]
fn the_narrator_can_be_a_man_or_a_woman_and_older() {
    let mut profile = of(Vec::new());
    cast(&mut profile, "harp", &sixty_voices());
    let mut unwanted = Vec::new();
    for (wanted, gender) in [(Wanted::Man, Gender::Male), (Wanted::Woman, Gender::Female)] {
        assert_eq!(recast_as(&mut profile, None, wanted, &mut unwanted).gender, gender);
    }
    assert_eq!(recast_as(&mut profile, None, Wanted::Older, &mut unwanted).gender, Gender::Female);
}

#[test]
fn nobody_can_be_recast_who_is_not_there() {
    let mut profile = of(Vec::new());
    let nobody = CharacterId("nobody".into());
    assert!(!recast(&mut profile, Some(&nobody), Wanted::Man, "harp", &sixty_voices(), &mut Vec::new()));
}

#[test]
fn whoever_is_said_to_have_a_deep_voice_gets_one() {
    let man = |id: &str, manner: &[&str]| somebody(id, Gender::Male, AgeGroup::Middle, manner, weight::MAIN);
    let mut profile = of(vec![man("orlo", &["deep"]), man("ben", &[]), man("carl", &["high-pitched"])]);
    cast(&mut profile, HARP, &sixty_voices());
    let cards = sixty_voices();
    let pitch = |id: &str| card(&cards, choice(&profile, id)).pitch_hz;
    assert!(pitch("orlo") < pitch("ben") && pitch("ben") < pitch("carl"));
}

#[test]
fn people_of_whom_nothing_is_known_take_turns() {
    let cards = sixty_voices();
    let gender = |choice: &VoiceChoice| cards.iter().find(|card| card.id == choice.voice).unwrap().gender;
    let mut profile = Profile::default();
    for name in ["Xeltharion", "Quorv", "Zyx", "Orrim"] {
        welcome(&mut profile, stranger(&name.to_lowercase(), name), HARP, &cards);
    }
    let genders: Vec<_> =
        profile.cast.iter().map(|somebody| gender(somebody.voices.on(HARP).unwrap())).collect();
    assert_eq!(genders, [Gender::Female, Gender::Male, Gender::Female, Gender::Male]);
}

#[test]
fn voices_that_are_taken_for_each_other_do_not_meet() {
    let mut cards = sixty_voices();
    let two = |cards: &[VoiceCard]| {
        let mut profile = Profile::default();
        welcome(&mut profile, stranger("mira", "Mira's mother"), HARP, cards);
        welcome(&mut profile, stranger("ada", "Ada's mother"), HARP, cards);
        let voice = |place: usize| profile.cast[place].voices.on(HARP).unwrap().voice.clone();
        (voice(0), voice(1))
    };
    let (mira, ada) = two(&cards);
    cards.iter_mut().find(|card| card.id == mira).unwrap().alike.push(ada.clone());
    let (still, other) = two(&cards);
    assert_eq!(still, mira);
    assert_ne!(other, ada);
}
