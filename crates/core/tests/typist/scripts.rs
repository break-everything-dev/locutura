//! Texts for the typist. All of them were written for this purpose.

use super::Page;

fn page(name: &str, text: &str) -> Page {
    Page { name: (!name.is_empty()).then(|| name.to_owned()), text: text.to_owned(), added: false }
}

fn pages(texts: &[(&str, &str)]) -> Vec<Page> {
    texts.iter().map(|(name, text)| page(name, text)).collect()
}

/// Talk and telling, with everything that ordinary dialogue brings along.
pub fn harbour() -> Vec<Page> {
    pages(&[
        ("", "The last ferry had left an hour ago, and the harbour smelled of rain and diesel."),
        ("Ada", "You are late."),
        ("Ben", "I know, I know. The bridge was closed, so I had to walk all the way around the old mill."),
        ("Ada", "In this weather?"),
        ("Ben", "Well... I did have an umbrella. For the first ten minutes, anyway."),
        ("", "He held up something that had once been an umbrella."),
        ("Ada", "I see. I suppose that means Dr. Okoro has already gone home."),
        ("Ben", "She left a note! Look, it says: \"Back at 6.30, do not touch the blue wire.\""),
        ("Ada", "And did you touch it?"),
        ("Ben", "I... may have looked at it from very close by."),
        ("", "Somewhere behind the warehouse, a siren began to howl."),
        ("Ada", "Ben."),
        ("Ben", "Yes?"),
        ("Ada", "Run."),
    ])
}

/// What makes sentences hard to find and passages hard to tell apart.
pub fn traps() -> Vec<Page> {
    pages(&[
        ("Mia", "No. 5 is the red door, next to Mr. Hale and J. Okoro."),
        ("Mia", "No. That one is locked."),
        ("Tom", "It costs 3.5 coins, i.e. more than we have, etc. and so on."),
        ("Tom", "It costs too much, that is all I am saying."),
        ("Mia", "..."),
        ("Tom", "...what?"),
        ("Mia", "I know."),
        ("Tom", "I know what you are going to say."),
        ("Mia", "I know what you are thinking, too!"),
        ("Mia", "Wait—what is that? No, no... it cannot be!"),
        ("Tom", "\"Property of the night watch,\" it says. \"Keep out.\""),
        ("Tom", "The clock says 10:45, but the clock has been wrong since 1987. Nobody ever fixed it."),
        ("Mia", "I'll tell you what: I'll go left, you'll go right, and we'll meet at the well."),
        ("Mia", "So be it"),
        ("", "Meanwhile, at the old observatory on the hill"),
    ])
}

/// Long sentences without many commas.
pub fn letter() -> Vec<Page> {
    pages(&[
        (
            "",
            "Dear sister, by the time you read this I will have crossed the mountains with nothing but a \
             lantern and the map that our grandmother drew when she was a girl.",
        ),
        (
            "",
            "The people here keep bees in the walls of their houses and swear that the humming helps the \
             children to sleep through the storms that come down from the glacier every autumn.",
        ),
        (
            "",
            "I have not slept since Tuesday; not because of the storms, but because somebody walks on the roof.",
        ),
    ])
}

/// A screen that fills with text click by click, and is emptied now and then.
pub fn chronicle() -> Vec<Page> {
    let mut pages = pages(&[
        ("", "The town had two clocks, and they had not agreed since the flood."),
        ("", "\nThe one on the church was fast. The one on the town hall was simply wrong."),
        ("", "\n\"Then what time is it?\" I asked."),
        ("", "\n\"That depends,\" said the clockmaker, \"on whom you want to meet.\""),
        ("", "\nHe wound both of them every Sunday all the same."),
        ("", "On the first of May the clocks struck noon together."),
        ("", "\nNobody in the square said a word. Even the pigeons seemed to be counting."),
        ("", "\nI looked at the clockmaker, and he looked at me."),
    ]);
    for (number, page) in pages.iter_mut().enumerate() {
        page.added = number % 5 != 0;
        page.text = page.text.trim_start().to_owned();
    }
    pages
}

pub fn all() -> Vec<(&'static str, Vec<Page>)> {
    vec![("harbour", harbour()), ("traps", traps()), ("letter", letter()), ("chronicle", chronicle())]
}
