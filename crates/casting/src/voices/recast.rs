use locutura_core::{AgeGroup, Basis, CharacterId, Fact, Gender, Profile, VoiceCard, Wanted};

use super::{
    assign::{choose, heard_by_now},
    fit::Ensemble,
    weight,
    wish::{Register, Wish},
};

/// Gives somebody, or the narrator, another voice on this engine, because the player does not like the one
/// they have. Says `false` if there is nobody with that id, or no other voice.
///
/// What the player says about a character becomes a fact that nothing overrules. About the narrator nothing
/// is remembered but the voice. `unwanted` remembers the voices that have been turned down: whoever asks for
/// another one several times wants to hear several, and not two in turn. When all of them have been heard,
/// it begins anew.
pub fn recast(
    profile: &mut Profile,
    who: Option<&CharacterId>,
    wanted: Wanted,
    engine: &str,
    cards: &[VoiceCard],
    unwanted: &mut Vec<String>,
) -> bool {
    let place = who.map(|id| profile.cast.iter().position(|somebody| somebody.id == *id));
    let Some(place) = place.map_or(Some(None), |place| place.map(Some)) else { return false };
    let voices = place.map_or(&mut profile.narrator, |place| &mut profile.cast[place].voices);
    let current = voices.take(engine);
    let card = current.as_ref().and_then(|choice| cards.iter().find(|card| card.id == choice.voice));
    unwanted.extend(card.map(|card| card.id.clone()));

    let (wish, weight) = match place {
        None => (narrator_instead_of(card, wanted), weight::NARRATOR),
        Some(place) => {
            let somebody = &mut profile.cast[place];
            match wanted {
                Wanted::Another => {}
                Wanted::Woman => somebody.gender = said_by_player(Gender::Female),
                Wanted::Man => somebody.gender = said_by_player(Gender::Male),
                Wanted::Younger => somebody.age = said_by_player(younger(somebody.age.value)),
                Wanted::Older => somebody.age = said_by_player(older(somebody.age.value)),
            }
            (Wish::of(somebody), somebody.weight)
        }
    };
    let mut ensemble = Ensemble::of(cards);
    let heard = heard_by_now(profile, engine, &ensemble);
    let suits = |card: &VoiceCard| match wish.register {
        Register::Woman => card.gender == Gender::Female,
        Register::Man => card.gender == Gender::Male,
        Register::Between | Register::Any => true,
    };
    if !cards.iter().any(|card| suits(card) && !unwanted.contains(&card.id)) {
        *unwanted = card.map(|card| card.id.clone()).into_iter().collect();
    }
    ensemble.voices.retain(|voice| !unwanted.contains(&voice.card.id));
    let chosen = choose(&ensemble, &wish, weight, &heard, engine);
    let has_changed = chosen.is_some();
    let voices = place.map_or(&mut profile.narrator, |place| &mut profile.cast[place].voices);
    chosen.or(current).into_iter().for_each(|choice| voices.give(choice));
    has_changed
}

fn narrator_instead_of(card: Option<&VoiceCard>, wanted: Wanted) -> Wish {
    let usual = Wish::narrator();
    let age = card.map_or(usual.age, |card| card.age);
    let register = match card.map(|card| card.gender) {
        Some(Gender::Female) => Register::Woman,
        Some(Gender::Male) => Register::Man,
        _ => Register::Any,
    };
    match wanted {
        Wanted::Another => usual,
        Wanted::Woman => Wish { register: Register::Woman, ..usual },
        Wanted::Man => Wish { register: Register::Man, ..usual },
        Wanted::Younger => Wish { register, age: younger(age), ..usual },
        Wanted::Older => Wish { register, age: older(age), ..usual },
    }
}

fn said_by_player<T>(value: T) -> Fact<T> {
    Fact { value, basis: Basis::Player, why: "You have said so.".to_owned() }
}

const fn younger(age: AgeGroup) -> AgeGroup {
    match age {
        AgeGroup::Child | AgeGroup::Teen => AgeGroup::Child,
        AgeGroup::Young => AgeGroup::Teen,
        AgeGroup::Middle => AgeGroup::Young,
        AgeGroup::Old => AgeGroup::Middle,
    }
}

const fn older(age: AgeGroup) -> AgeGroup {
    match age {
        AgeGroup::Child => AgeGroup::Teen,
        AgeGroup::Teen => AgeGroup::Young,
        AgeGroup::Young => AgeGroup::Middle,
        AgeGroup::Middle | AgeGroup::Old => AgeGroup::Old,
    }
}
