use std::time::Duration;

use locutura_core::Picture;

use crate::{Stage, Truth};

/// Somebody plays the made-up game: a [`Stage`] with a clock and a button for "next".
///
/// The clock is that of the caller. All times are counted from the same beginning and never go back.
pub struct Playthrough {
    stage: Stage,
    beat: usize,
    /// When the beat began. Earlier than it really did if the player did not want to wait for the text.
    began: Duration,
    /// How much the beat has been moved ahead because of that.
    ahead: Duration,
    /// The pause before the game goes on by itself, if it does.
    auto: Option<Duration>,
}

impl Playthrough {
    /// Begins at the first line. With `auto`, the game goes on by itself that long after a line is
    /// complete.
    pub fn new(stage: Stage, auto: Option<Duration>) -> Self {
        Self { stage, beat: 0, began: Duration::ZERO, ahead: Duration::ZERO, auto }
    }

    /// The stage on which it is played.
    pub fn stage_mut(&mut self) -> &mut Stage {
        &mut self.stage
    }

    /// The player presses "next": a line that is still being typed is completed, otherwise the next one
    /// begins. After the last one it is the first one's turn again.
    pub fn press_next(&mut self, now: Duration) {
        self.catch_up(now);
        let missing = self.stage.typing_time(self.beat).saturating_sub(self.since(now));
        if missing.is_zero() { self.turn_page(now) } else { self.ahead += missing }
    }

    /// Lets the game go on by itself from now on, or stops that.
    pub fn set_auto(&mut self, auto: Option<Duration>) {
        self.auto = auto;
    }

    /// Whether the game goes on by itself.
    pub fn is_auto(&self) -> bool {
        self.auto.is_some()
    }

    /// Draws the game as it is now.
    pub fn draw(&mut self, now: Duration, into: &mut Picture) -> Truth {
        self.catch_up(now);
        self.stage.draw(self.beat, self.since(now), into)
    }

    /// When there will be something else to see. Nothing if the game waits for the player.
    pub fn next_change(&self, now: Duration) -> Option<Duration> {
        let since = self.since(now);
        let drawn = self.stage.next_change(self.beat, since);
        let turned = self.auto.map(|pause| self.stage.typing_time(self.beat) + pause);
        drawn.into_iter().chain(turned).min().map(|next| now + next.saturating_sub(since))
    }

    /// Turns the pages that the game has turned by itself since it was looked at.
    fn catch_up(&mut self, now: Duration) {
        while let Some(pause) = self.auto {
            let ends = (self.began + self.stage.typing_time(self.beat) + pause).saturating_sub(self.ahead);
            if ends > now {
                break;
            }
            self.turn_page(ends);
        }
    }

    fn turn_page(&mut self, now: Duration) {
        self.beat = (self.beat + 1) % self.stage.story().beats.len();
        (self.began, self.ahead) = (now, Duration::ZERO);
    }

    fn since(&self, now: Duration) -> Duration {
        now.saturating_sub(self.began) + self.ahead
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Story, Style};

    fn game(auto: Option<Duration>) -> Playthrough {
        let story = Story::parse("One two three.\nFour.").unwrap();
        let style = Style { letters_per_second: 10.0, marker: false, ..Style::default() };
        Playthrough::new(Stage::new(story, style, 160, 90), auto)
    }

    fn text(game: &mut Playthrough, millis: u64) -> String {
        game.draw(Duration::from_millis(millis), &mut Picture::default()).text
    }

    #[test]
    fn the_first_press_completes_the_line_and_the_second_goes_on() {
        let mut game = game(None);
        assert_eq!(text(&mut game, 350), "One");
        game.press_next(Duration::from_millis(400));
        assert_eq!(text(&mut game, 400), "One two three.");
        game.press_next(Duration::from_millis(500));
        assert_eq!(text(&mut game, 710), "Fo");
        assert_eq!(text(&mut game, 60_000), "Four.");
    }

    #[test]
    fn without_a_player_a_complete_line_stays() {
        let mut game = game(None);
        assert_eq!(text(&mut game, 60_000), "One two three.");
        assert_eq!(game.next_change(Duration::from_secs(60)), None);
    }

    #[test]
    fn on_its_own_the_game_goes_round_in_circles() {
        let mut game = game(Some(Duration::from_secs(1)));
        assert_eq!(text(&mut game, 2300), "One two three.", "1.4 seconds of typing and a second of pause");
        assert_eq!(text(&mut game, 2650), "Fo");
        assert_eq!(text(&mut game, 2400 + 1500 + 350), "One");
        assert_eq!(game.next_change(Duration::from_millis(4250)).map(|next| next.as_millis()), Some(4300));
    }
}
