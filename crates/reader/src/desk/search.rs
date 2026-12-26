use std::time::Duration;

use locutura_core::{Area, Areas, Moment};

use crate::client::Question;

/// Between two looks: long enough for a game to type on.
const PAUSE: Duration = Duration::from_millis(700);
/// So many looks, and then the best result has to do.
const LOOKS: u32 = 7;
/// Before a search begins again that nobody has asked for.
const AGAIN: Duration = Duration::from_secs(3);
/// So sure has a result to be that nobody has asked for and nobody has checked.
const SURE: f32 = 0.6;
/// Two results are the same if no edge differs by more, in parts of the picture.
const SAME: f32 = 0.02;

/// The search for the text box, over several pictures: on a line that is half typed one sees half of the
/// box. It is over when two pictures give the same.
#[derive(Debug)]
pub struct Search {
    /// Whoever has asked for it. If nobody has, the search goes on until there is a sure result.
    questions: Vec<Question>,
    last: Option<Areas>,
    best: Option<(Areas, f32)>,
    looks: u32,
    next: Option<Moment>,
    /// The number of the last picture.
    seen: Option<u64>,
}

/// What a search has come to.
#[derive(Debug)]
pub struct Found {
    /// The areas and how sure they are, if there are any.
    pub areas: Option<(Areas, f32)>,
    /// Who wants to know.
    pub questions: Vec<Question>,
}

impl Search {
    /// Begins now.
    pub const fn new(now: Moment) -> Self {
        Self { questions: Vec::new(), last: None, best: None, looks: 0, next: Some(now), seen: None }
    }

    /// Begins a little later.
    pub fn later(now: Moment) -> Self {
        Self::new(now + AGAIN)
    }

    /// Somebody wants to know the result.
    pub fn ask(&mut self, question: Question, now: Moment) {
        if self.questions.is_empty() {
            *self = Self::new(now);
        }
        self.questions.push(question);
    }

    /// Whether somebody waits for the result.
    pub const fn is_asked_for(&self) -> bool {
        !self.questions.is_empty()
    }

    /// When to take the next picture.
    pub const fn due(&self) -> Option<Moment> {
        self.next
    }

    /// A picture is being taken.
    pub const fn begin(&mut self) {
        self.next = None;
    }

    /// The picture is there. Returns whether it is worth looking at. If nobody waits, a picture that stays
    /// is not.
    pub fn is_worth_a_look(&mut self, picture: u64) -> bool {
        self.seen.replace(picture) != Some(picture) || !self.questions.is_empty() || self.looks > 0
    }

    /// There was nothing to look at.
    pub fn postpone(&mut self, now: Moment) {
        self.next = Some(now + AGAIN);
    }

    /// Takes note of a result. Returns something if the search is over.
    pub fn note(&mut self, result: Option<(Areas, f32)>, now: Moment) -> Option<Found> {
        self.looks += 1;
        let areas = result.map(|(areas, _)| areas);
        let confirmed =
            areas.is_some_and(|areas| self.last.is_some_and(|last| is_same(last.text, areas.text)));
        self.last = areas;
        if let Some(better) = result.filter(|(_, sure)| self.best.is_none_or(|(_, best)| *sure >= best)) {
            self.best = Some(better);
        }
        if !confirmed && self.looks < LOOKS {
            self.next = Some(now + PAUSE);
            return None;
        }
        let found = if confirmed { result } else { self.best };
        if self.questions.is_empty() && found.is_none_or(|(_, sure)| !confirmed || sure < SURE) {
            *self = Self { seen: self.seen, ..Self::later(now) };
            return None;
        }
        self.next = None;
        Some(Found { areas: found, questions: std::mem::take(&mut self.questions) })
    }

    /// It cannot be done, for this reason.
    pub fn give_up(&mut self, why: &str, now: Moment) {
        self.questions.drain(..).for_each(|question| question.fail(why));
        self.postpone(now);
    }
}

/// Whether two areas are the same but for what no eye can see.
pub fn is_same(one: Option<Area>, other: Option<Area>) -> bool {
    let edges = |area: Area| [area.left(), area.top(), area.width(), area.height()];
    match (one, other) {
        (Some(one), Some(other)) => {
            edges(one).iter().zip(edges(other)).all(|(one, other)| (one - other).abs() < SAME)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;

    fn areas(width: f32) -> Areas {
        Areas { text: Area::new(0.1, 0.7, width, 0.2).ok(), ..Areas::default() }
    }

    fn results(search: &mut Search, results: &[Option<(f32, f32)>]) -> Option<(usize, Found)> {
        results.iter().enumerate().find_map(|(number, result)| {
            let now = search.due().unwrap();
            search.begin();
            let result = result.map(|(width, sure)| (areas(width), sure));
            search.note(result, now).map(|found| (number, found))
        })
    }

    #[test]
    fn a_result_counts_when_two_pictures_agree() {
        let mut search = Search::new(Moment::default());
        let (number, found) =
            results(&mut search, &[Some((0.3, 0.7)), Some((0.6, 0.8)), Some((0.8, 0.9)), Some((0.81, 0.9))])
                .unwrap();
        assert_eq!(number, 3);
        assert_eq!(found.areas.unwrap().0, areas(0.81));
    }

    #[test]
    fn whoever_asks_gets_the_best_there_is_after_a_while() {
        let mut search = Search::new(Moment::default());
        let (client, _lines) = Client::new();
        search.ask(Question::new(client, 1), Moment::default());
        let looks = [None, Some((0.3, 0.4)), Some((0.6, 0.5)), None, Some((0.4, 0.2)), None, None];
        let (_, found) = results(&mut search, &looks).unwrap();
        assert_eq!(found.areas, Some((areas(0.6), 0.5)));
        assert_eq!(found.questions.len(), 1);
    }

    #[test]
    fn without_a_question_an_unsure_result_is_no_result() {
        let mut search = Search::new(Moment::default());
        assert!(results(&mut search, &[Some((0.3, 0.4)); 12]).is_none());
        assert!(search.is_worth_a_look(5));
        assert!(!search.is_worth_a_look(5) || search.looks > 0, "a menu that stays is looked at once");
    }
}
