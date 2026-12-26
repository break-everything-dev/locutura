use locutura_core::{AgeGroup, Basis, Character, Gender, Profile, VoiceCard, VoiceChoice};

use super::{
    fit::{Ensemble, Heard, adjusted, crowding},
    weight,
    wish::{Register, Wish},
};
use crate::{
    names::{is_mask, listen_to},
    store::{LONGEST_NAME, MOST_CHARACTERS},
    text::tidy,
};

/// The name of whoever hides behind signs, however many there are.
const MASKED: &str = "???";

/// Gives a voice on this engine to the narrator and to everybody who has none, and says whether anything has
/// changed. `cards` are the voices of the engine that speak the language of the game.
///
/// The narrator chooses first, then the cast by weight. Whoever has a voice keeps it, unless the engine no
/// longer has it; what the player has chosen stays in any case, as do the voices on other engines. The
/// same profile and cards give the same voices on every computer.
pub fn cast(profile: &mut Profile, engine: &str, cards: &[VoiceCard]) -> bool {
    let ensemble = Ensemble::of(cards);
    let keeps =
        |choice: &VoiceChoice| choice.chosen_by_player || cards.iter().any(|card| card.id == choice.voice);
    let mut heard = heard_by_now(profile, engine, &ensemble);

    let mut waiting: Vec<usize> = (0..profile.cast.len())
        .filter(|&place| !profile.cast[place].voices.on(engine).is_some_and(keeps))
        .collect();
    waiting.sort_by_key(|&place| {
        (std::cmp::Reverse(profile.cast[place].weight), profile.cast[place].id.clone())
    });

    let mut changed = false;
    if !profile.narrator.on(engine).is_some_and(keeps)
        && let Some(choice) = choose(&ensemble, &Wish::narrator(), weight::NARRATOR, &heard, engine)
    {
        heard.extend(hear(&ensemble, &choice, weight::NARRATOR));
        profile.narrator.give(choice);
        changed = true;
    }
    for place in waiting {
        let wish = Wish::of(&profile.cast[place]);
        let turn = (wish.register == Register::Any).then(|| whose_turn(profile, engine, cards));
        let somebody = &mut profile.cast[place];
        if let Some(choice) = choose_in_turn(&ensemble, &wish, turn, somebody.weight, &heard, engine) {
            heard.extend(hear(&ensemble, &choice, somebody.weight));
            somebody.voices.give(choice);
            changed = true;
        }
    }
    changed
}

/// Takes somebody into the cast who speaks for the first time and whom no source knows, with a voice at once.
/// Says `false`, and changes nothing, if they are in it already or if the cast is full, which hardly a game
/// can bring about, but a name plate that is misread again and again can.
///
/// Usually only the name is known. Whom it belongs to is guessed as far as that is safe.
pub fn welcome(profile: &mut Profile, newcomer: Character, engine: &str, cards: &[VoiceCard]) -> bool {
    let is_known = profile.cast.iter().any(|known| known.id == newcomer.id);
    if is_known || profile.cast.len() >= MOST_CHARACTERS {
        return false;
    }
    let mut newcomer = newcomer;
    newcomer.name =
        if is_mask(&newcomer.name) { MASKED.to_owned() } else { tidy(&newcomer.name, LONGEST_NAME) };
    newcomer.weight = newcomer.weight.max(weight::NEWCOMER);
    let says = listen_to(&newcomer.name);
    if newcomer.gender.basis == Basis::Default {
        newcomer.gender = says.gender;
    }
    if newcomer.age.basis == Basis::Default {
        newcomer.age = says.age;
    }
    profile.cast.push(newcomer);
    cast(profile, engine, cards);
    true
}

/// Everybody who has a voice on that engine.
pub(super) fn heard_by_now<'a>(profile: &Profile, engine: &str, ensemble: &Ensemble<'a>) -> Vec<Heard<'a>> {
    let everybody = profile.cast.iter().map(|somebody| (&somebody.voices, somebody.weight));
    let everybody = everybody.chain([(&profile.narrator, weight::NARRATOR)]);
    everybody.filter_map(|(voices, weight)| hear(ensemble, voices.on(engine)?, weight)).collect()
}

/// Whether the next one of whom nothing is known gets a woman's or a man's voice: they take turns. What is
/// already there decides, so that it is the same after a restart.
fn whose_turn(profile: &Profile, engine: &str, cards: &[VoiceCard]) -> Register {
    let of_unknown = |gender: Gender| {
        let unknown = profile.cast.iter().filter(|one| Wish::of(one).register == Register::Any);
        let voices = unknown.filter_map(|one| one.voices.on(engine));
        voices
            .filter(|choice| cards.iter().any(|card| card.id == choice.voice && card.gender == gender))
            .count()
    };
    if of_unknown(Gender::Female) > of_unknown(Gender::Male) { Register::Man } else { Register::Woman }
}

/// Chooses for somebody of whom nothing is known but the name, if there is a `turn`. Otherwise all of them
/// would sound alike: the best voices of an engine are often those of one kind of people.
fn choose_in_turn(
    ensemble: &Ensemble,
    wish: &Wish,
    turn: Option<Register>,
    weight: u32,
    heard: &[Heard],
    engine: &str,
) -> Option<VoiceChoice> {
    let Some(register) = turn else { return choose(ensemble, wish, weight, heard, engine) };
    let gender = if register == Register::Man { Gender::Male } else { Gender::Female };
    let of_that_kind = ensemble.only(gender);
    let ensemble = if of_that_kind.voices.is_empty() { ensemble } else { &of_that_kind };
    choose(ensemble, wish, weight, heard, engine)
}

/// The voice that misses the wish least and is mistaken least for others. Nothing if there are no voices.
pub(super) fn choose(
    ensemble: &Ensemble,
    wish: &Wish,
    weight: u32,
    heard: &[Heard],
    engine: &str,
) -> Option<VoiceChoice> {
    // If nothing is known but the name, to be told apart is all that a voice can do.
    let distance = if wish.register == Register::Any && wish.age != AgeGroup::Child { 2.0 } else { 1.0 };
    let penalty = |voice| ensemble.misfit(wish, voice, weight) + distance * crowding(voice, weight, heard);
    let judged = ensemble.voices.iter().map(|voice| (penalty(voice), voice));
    let (_, voice) = judged.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(adjusted(ensemble, wish, voice, heard, engine))
}

fn hear<'a>(ensemble: &Ensemble<'a>, choice: &VoiceChoice, weight: u32) -> Option<Heard<'a>> {
    let voice = *ensemble.voices.iter().find(|voice| voice.card.id == choice.voice)?;
    Some(Heard { voice, shift: choice.shift, weight })
}
