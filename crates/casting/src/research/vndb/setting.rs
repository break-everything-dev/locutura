//! A sentence about the story, in our own words, from tags that give nothing away.

use locutura_core::{Basis, Fact};

use super::answers::{Vn, year};
use crate::text::list;

/// Tags with less approval than this are more opinion than fact.
const LEAST_RATING: f32 = 1.0;
const MOST_GENRES: usize = 3;

const GENRES: [(&str, &str); 29] = [
    ("Fantasy", "fantasy"),
    ("High Fantasy", "fantasy"),
    ("Low Fantasy", "fantasy"),
    ("Medieval Fantasy", "medieval fantasy"),
    ("Dark Fantasy", "dark fantasy"),
    ("Urban Fantasy", "urban fantasy"),
    ("Contemporary Fantasy", "urban fantasy"),
    ("Science Fiction", "science fiction"),
    ("Hard Science Fiction", "science fiction"),
    ("Science Fantasy", "science fantasy"),
    ("Cyberpunk", "cyberpunk"),
    ("Dystopia", "dystopia"),
    ("Horror", "horror"),
    ("Psychological Horror", "horror"),
    ("Mystery", "mystery"),
    ("Detective Work", "detective story"),
    ("Thriller", "thriller"),
    ("Suspense", "suspense"),
    ("Action", "action"),
    ("Drama", "drama"),
    ("Family Drama", "drama"),
    ("Coming-of-Age Drama", "drama"),
    ("Romance", "romance"),
    ("Slice of Life", "everyday life"),
    ("Slice of Life Comedy", "comedy"),
    ("School Life Comedy", "comedy"),
    ("Comedy", "comedy"),
    ("Black Comedy", "black comedy"),
    ("Fairy Tale", "fairy tale"),
];

const PLACES: [(&str, &str); 12] = [
    ("Magic School", "at a school of magic"),
    ("High School", "at a school"),
    ("School", "at a school"),
    ("All-girls School", "at a school"),
    ("School Dormitory", "at a school"),
    ("University", "at a university"),
    ("Office", "in an office"),
    ("Hospital", "in a hospital"),
    ("Spaceship", "on a spaceship"),
    ("Space", "in space"),
    ("Island", "on an island"),
    ("Countryside", "in the country"),
];

const TIMES: [(&str, &str); 19] = [
    ("Modern Day Tokyo", "in present-day Tokyo"),
    ("Modern Day Japan", "in present-day Japan"),
    ("Fictional Modern Day Japanese Town", "in present-day Japan"),
    ("Fictional Modern Day Japanese Countryside", "in present-day Japan"),
    ("Modern Day United States of America", "in the United States of today"),
    ("Modern Day Europe", "in present-day Europe"),
    ("Past Japan", "in historical Japan"),
    ("Past Europe", "in historical Europe"),
    ("Past China", "in historical China"),
    ("Past Earth", "in the past"),
    ("19th Century", "in the 19th century"),
    ("20th Century", "in the 20th century"),
    ("Future Japan", "in the Japan of the future"),
    ("Future Earth", "in the future"),
    ("Post Apocalyptic Earth", "after the end of the world as we know it"),
    ("Past Setting in a Fictional World", "in an invented world of the past"),
    ("Future Setting in a Fictional World", "in an invented world of the future"),
    ("Fictional World", "in an invented world"),
    ("Modern Day Earth", "in the present"),
];

/// "Mystery, drama and romance, at a school in present-day Japan. From 2004, about 40 hours long."
pub fn of(vn: &Vn) -> Option<Fact<String>> {
    let mut tags: Vec<(&str, f32)> = vn
        .tags
        .iter()
        .filter(|tag| tag.category == "cont" && tag.spoiler == 0 && !tag.lie && tag.rating >= LEAST_RATING)
        .map(|tag| (tag.name.as_str(), tag.rating))
        .collect();
    tags.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));

    let mut genres: Vec<&str> = Vec::new();
    for (tag, _) in &tags {
        if let Some((_, genre)) = GENRES.iter().find(|(name, _)| name == tag) {
            if !genres.contains(genre) && genres.len() < MOST_GENRES {
                genres.push(genre);
            }
        }
    }
    // The tables are in order of what says most, so the first that applies is taken.
    let first = |table: &[(&str, &'static str)]| {
        table.iter().find(|(name, _)| tags.iter().any(|(tag, _)| tag == name)).map(|(_, words)| *words)
    };
    let scene: Vec<&str> = [first(&PLACES), first(&TIMES)].into_iter().flatten().collect();
    let story = [list(&genres), scene.join(" ")].into_iter().filter(|part| !part.is_empty());
    let story = story.collect::<Vec<_>>().join(", ");

    let since = year(vn.released.as_deref()).map(|year| format!("from {year}"));
    let hours = vn.length_minutes.map(|minutes| match (minutes + 30) / 60 {
        0 | 1 => "about an hour long".to_owned(),
        hours => format!("about {hours} hours long"),
    });
    let facts = [since, hours].into_iter().flatten().collect::<Vec<_>>().join(", ");

    let sentences: Vec<String> =
        [story, facts].into_iter().filter(|part| !part.is_empty()).map(|part| sentence(&part)).collect();
    (!sentences.is_empty()).then(|| Fact {
        value: sentences.join(" "),
        basis: Basis::Documented,
        why: "Put together from what VNDB lists.".to_owned(),
    })
}

fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().map(|letter| letter.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", letters.as_str())
}
