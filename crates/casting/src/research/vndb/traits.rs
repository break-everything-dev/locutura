//! The only traits that are looked at. The database has thousands, most of them about bodies, clothes and
//! what people do to each other. None of that is audible, and none of it is any of our business.

use locutura_core::AgeGroup;

/// What a trait says about a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// How old somebody looks. That is the age to sound like, even for a vampire of 300 years.
    Looks(AgeGroup),
    /// Something from which the age follows.
    Suggests(AgeGroup),
    /// A word about the way of speaking or the temper. All of them are clues for `voices::clues`.
    Manner(&'static str),
}

use AgeGroup::{Child, Middle, Old, Teen, Young};
use Says::{Looks, Manner, Suggests};

/// Group, name, and what it says. The more a trait says about speaking, the further up it stands: only the
/// first few of somebody's traits are kept.
pub const ALLOWED: [(&str, &str, Says); 107] = [
    ("Body", "Infant", Looks(Child)),
    ("Body", "Kid", Looks(Child)),
    ("Body", "Teen", Looks(Teen)),
    ("Body", "Young-adult", Looks(Young)),
    ("Body", "Adult", Looks(Middle)),
    ("Body", "Old", Looks(Old)),
    ("Role", "Elementary School Student", Suggests(Child)),
    ("Role", "Middle School Student", Suggests(Teen)),
    ("Role", "High School Student", Suggests(Teen)),
    ("Role", "Tenth Grader", Suggests(Teen)),
    ("Role", "Eleventh Grader", Suggests(Teen)),
    ("Role", "Twelfth Grader", Suggests(Teen)),
    ("Role", "University Student", Suggests(Young)),
    ("Role", "Grandparent", Suggests(Old)),
    ("Role", "Grandmother", Suggests(Old)),
    ("Role", "Grandfather", Suggests(Old)),
    ("Role", "Parent", Suggests(Middle)),
    ("Role", "Mother", Suggests(Middle)),
    ("Role", "Father", Suggests(Middle)),
    // The way of speaking
    ("Personality", "Loud", Manner("loud")),
    ("Personality", "Quiet", Manner("quiet")),
    ("Personality", "Taciturn", Manner("taciturn")),
    ("Personality", "Laconic Speech", Manner("laconic")),
    ("Personality", "Talkative", Manner("talkative")),
    ("Personality", "Gossipy", Manner("talkative")),
    ("Personality", "Stutter", Manner("stuttering")),
    ("Personality", "Keigo", Manner("formal")),
    ("Personality", "Archaic Dialect", Manner("old-fashioned")),
    ("Personality", "Old-fashioned", Manner("old-fashioned")),
    ("Personality", "Masculine Speech", Manner("rough")),
    ("Personality", "Sharp-tongued", Manner("sharp-tongued")),
    ("Personality", "Blunt", Manner("blunt")),
    ("Personality", "Grumbler", Manner("grumpy")),
    // The temper
    ("Personality", "Energetic", Manner("energetic")),
    ("Personality", "Hotblooded", Manner("hot-blooded")),
    ("Personality", "Cheerful", Manner("cheerful")),
    ("Personality", "Deredere", Manner("cheerful")),
    ("Personality", "Outgoing", Manner("outgoing")),
    ("Personality", "Friendly", Manner("friendly")),
    ("Personality", "Kind", Manner("kind")),
    ("Personality", "Ara Ara", Manner("motherly")),
    ("Personality", "Docile", Manner("meek")),
    ("Personality", "Shy", Manner("shy")),
    ("Personality", "Timid", Manner("timid")),
    ("Personality", "Flustered", Manner("nervous")),
    ("Personality", "Coward", Manner("timid")),
    ("Personality", "Dandere", Manner("shy")),
    ("Personality", "Kuudere", Manner("cool")),
    ("Personality", "Stoic", Manner("stoic")),
    ("Personality", "Apathetic", Manner("listless")),
    ("Personality", "Reserved", Manner("reserved")),
    ("Personality", "Serious", Manner("serious")),
    ("Personality", "Strict", Manner("strict")),
    ("Personality", "Disciplinarian", Manner("strict")),
    ("Personality", "Assertive", Manner("commanding")),
    ("Personality", "Charismatic", Manner("charismatic")),
    ("Personality", "Confident", Manner("confident")),
    ("Personality", "Overconfident", Manner("boastful")),
    ("Personality", "Ore-sama", Manner("boastful")),
    ("Personality", "Arrogant", Manner("arrogant")),
    ("Personality", "Narcissist", Manner("arrogant")),
    ("Personality", "Grandiose", Manner("pompous")),
    ("Personality", "Chuunibyou", Manner("theatrical")),
    ("Personality", "Flamboyant", Manner("theatrical")),
    ("Personality", "Refined", Manner("refined")),
    ("Personality", "Cold-hearted", Manner("cold")),
    ("Personality", "Cruel", Manner("cruel")),
    ("Personality", "Violent", Manner("aggressive")),
    ("Personality", "Short-tempered", Manner("short-tempered")),
    ("Personality", "Rude", Manner("rude")),
    ("Personality", "Rebellious", Manner("rebellious")),
    ("Personality", "Tsundere", Manner("prickly")),
    ("Personality", "Modern Tsundere", Manner("prickly")),
    ("Personality", "Classic Tsundere", Manner("prickly")),
    ("Personality", "Mysterious", Manner("mysterious")),
    ("Personality", "Sly", Manner("sly")),
    ("Personality", "Cynic", Manner("sardonic")),
    ("Personality", "Mischievous", Manner("mischievous")),
    ("Personality", "Whimsical", Manner("playful")),
    ("Personality", "Funny", Manner("playful")),
    ("Personality", "Immature", Manner("childish")),
    ("Personality", "Naive", Manner("innocent")),
    ("Personality", "Airhead", Manner("dreamy")),
    ("Personality", "Daydreamer", Manner("dreamy")),
    ("Personality", "Absentminded", Manner("dreamy")),
    ("Personality", "Lazy", Manner("lazy")),
    ("Personality", "Sleepyhead", Manner("sleepy")),
    ("Personality", "Gloomy", Manner("gloomy")),
    ("Personality", "Pessimist", Manner("gloomy")),
    ("Personality", "Emotional", Manner("emotional")),
    ("Personality", "Romantic", Manner("emotional")),
    ("Personality", "Curious", Manner("curious")),
    ("Personality", "Tomboy", Manner("boyish")),
    ("Personality", "Effeminate", Manner("soft")),
    ("Personality", "Carefree", Manner("carefree")),
    ("Personality", "Relaxed", Manner("relaxed")),
    ("Personality", "Patient", Manner("patient")),
    ("Personality", "Mature", Manner("mature")),
    ("Personality", "Wise", Manner("wise")),
    ("Personality", "Humble", Manner("modest")),
    ("Personality", "Pragmatic", Manner("matter-of-fact")),
    ("Role", "Robot", Manner("mechanical")),
    ("Role", "Idol", Manner("bright")),
    ("Role", "Commander", Manner("commanding")),
    ("Role", "Monarch", Manner("dignified")),
    ("Role", "Butler", Manner("formal")),
    ("Role", "Ojousama", Manner("refined")),
];

/// What the allowed traits among these say, the more audible first.
pub fn read(traits: &[super::answers::Trait]) -> Vec<(&'static str, Says)> {
    let open: Vec<(&str, &str)> = traits
        .iter()
        .filter(|one| one.spoiler == 0 && !one.lie && !one.sexual)
        .map(|one| (one.group_name.as_str(), one.name.as_str()))
        .collect();
    ALLOWED
        .iter()
        .filter(|(group, name, _)| open.contains(&(*group, *name)))
        .map(|(_, name, says)| (*name, *says))
        .collect()
}
