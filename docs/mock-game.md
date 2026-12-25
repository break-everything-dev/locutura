# The made-up game

No real game may appear in this repository, so there is one of our own: *The Last Lamp of Averley*.
`crates/testkit` draws it, and beside every picture it says what is written on it and where. That makes
it the ground for tests, for measurements and for the pictures in the documentation.

![A young woman at a harbour in the evening, and a text box with what she says](pictures/mock-game.png)

## To play it

```bash
cargo run --release -p locutura-testkit --bin mock-game            # a window of 1280x720
cargo run --release -p locutura-testkit --bin mock-game -- --help  # everything that can be changed
```

Enter, Space or a click goes on, A switches auto-play on and off, Escape ends it. A few ways to make it
harder to read: `--moving --opacity 0.4`, `--paper --book`, `--fade 150`, `--stretch 2`.

`--headless FOLDER` opens no window and writes the pictures instead, each with a JSON file that says what
can be read on it. Places in it are left, top, width and height in pixels. With `--every 250` there are
also pictures of lines that are still being typed.

## In tests

```rust
let mut stage = Stage::new(Story::sample(), Style::default(), 1280, 720);
let truth = stage.draw(beat, since_it_began, &mut picture);
```

The same story, style, size and moment always give the same picture, to the last bit, and on every
system: nothing in it depends on a clock, on chance or on a function whose last digit differs from one
system to the next. `Truth` has the text so far, the text to come, who speaks and what the name plate
says, and the place of every line. `Playthrough` adds a clock and somebody who presses "next".

Tests that only need pictures depend on the crate without its default features, and so without a window:
`locutura-testkit = { workspace = true }` in `[dev-dependencies]`.

## Stories

A story is a text file in which every line is one screen. `--story FILE` plays it.

```text
# The title
Cast: Wren, Mr. Marsh        everybody who may speak
[harbour]                    where it happens from here on: harbour, street or workshop
The sea was calm.            the story being told
Wren: Who are you?           somebody speaks
Mr. Marsh as ???: Guess.     … under another name; only a shadow can be seen
! CRASH                      a sound across the picture of the next line
? What do you do?            a question to the player, followed by the options
- Run.
- Stay.
// A remark that nobody sees. Empty lines count for nothing.
```

(The explanations on the right are not a part of it.) The box has room for four lines of text.

## As a puppet

A test that looks at the window has to know what is on it. With `--puppet` the game has no clock of its
own: it stands still and obeys orders on standard input, one on each line. It ends when there is nothing
more to read.

| Order | What happens |
|---|---|
| `show BEAT MS` | shows that line of the story as it is so many milliseconds after its beginning |
| `size WxH` | makes the picture that large |
| `maximise`, `minimise`, `borderless`, `restore` | does that to the window |
| `front` | brings the window to the front and gives it the keyboard |
| `end` | ends the game |

After every picture it answers on standard output: `drawn BEAT MS WIDTH HEIGHT`. The test draws the same
picture with a `Stage` and compares. When a key for going on is pressed, it says `next` and stays where it
is.

## Fonts

[Nunito](https://github.com/googlefonts/nunito) and [Literata](https://github.com/googlefonts/literata),
unchanged, both under the SIL Open Font License 1.1. The licences lie beside them in
`crates/testkit/assets/fonts`.
