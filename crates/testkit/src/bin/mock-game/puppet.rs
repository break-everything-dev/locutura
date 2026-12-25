//! Orders from a test, one on each line of standard input.
//!
//! A test has to know what is on the window at a moment, so the game must not have a clock of its own.
//! After each picture the game answers with a line on standard output, `drawn BEAT MS WIDTH HEIGHT`, and
//! after each press of a key for going on with `next`.

use std::{io::BufRead, time::Duration};

use crate::options::size;

/// What a test can order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// `show BEAT MS`: draw that beat as it is so many milliseconds after its beginning.
    Show { beat: usize, since: Duration },
    /// `size WxH`: make the picture that large.
    Size(u32, u32),
    /// `maximise`
    Maximise,
    /// `minimise`
    Minimise,
    /// `restore`: be a usual window again, whatever it was before.
    Restore,
    /// `borderless`: fill the screen without a frame.
    Borderless,
    /// `front`: come to the front and take the keyboard.
    Front,
    /// `end`, or nothing more to read because the test has ended.
    End,
}

impl std::str::FromStr for Order {
    type Err = String;

    fn from_str(line: &str) -> Result<Self, String> {
        let words: Vec<_> = line.split_whitespace().collect();
        let unknown = || format!("“{line}” is not an order. They are listed in docs/mock-game.md.");
        Ok(match words[..] {
            ["show", beat, millis] => Self::Show {
                beat: beat.parse().map_err(|_| unknown())?,
                since: Duration::from_millis(millis.parse().map_err(|_| unknown())?),
            },
            ["size", wanted] => size(wanted).map(|(width, height)| Self::Size(width, height))?,
            ["maximise"] => Self::Maximise,
            ["minimise"] => Self::Minimise,
            ["restore"] => Self::Restore,
            ["borderless"] => Self::Borderless,
            ["front"] => Self::Front,
            ["end"] => Self::End,
            _ => return Err(unknown()),
        })
    }
}

/// Reads orders until there are no more, on a thread of its own.
pub fn listen(mut obey: impl FnMut(Order) + Send + 'static) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match line.parse() {
                Ok(order) => obey(order),
                Err(why) => eprintln!("{why}"),
            }
        }
        obey(Order::End);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_read() {
        let show = Order::Show { beat: 3, since: Duration::from_millis(1200) };
        assert_eq!("show 3 1200".parse(), Ok(show));
        assert_eq!("size 800x600".parse(), Ok(Order::Size(800, 600)));
        assert_eq!("minimise".parse(), Ok(Order::Minimise));
        assert!("show three".parse::<Order>().unwrap_err().contains("show three"));
    }
}
