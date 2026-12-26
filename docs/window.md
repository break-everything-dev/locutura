# The window

`locutura-window` is a Qt Quick program in `crates/window`, bound to Rust with CXX-Qt. It does no work
itself: everything comes from the reader over the socket that `crates/protocol` describes. It has two
faces, a small **panel** that lies over the game, and a **window** with the cast, the voices and the
settings.

```bash
export LOCUTURA_HOME=/tmp/pretend                                  # a home of its own, to be thrown away
cargo run -p locutura-window --example pretend_reader &            # an invented game that plays by itself
cargo run -p locutura-window                                       # … and the window on it
```

Enter in the terminal of the pretend reader is the shortcut for the panel. `pretend_reader fresh` shows the first start, `pretend_reader unmarked` a game whose text box nobody has
marked yet. The step about voices is only there while there is something to fetch: players who got everything together
with the program begin with the game. Building needs Qt 6.8 or newer with `qmake` in the `PATH`.

## Look at it

```bash
export QT_QPA_PLATFORM=offscreen
cargo run -p locutura-window --example photograph -- /tmp/pictures          # everything
cargo run -p locutura-window --example photograph -- /tmp/pictures panel    # what has "panel" in its name
```

A page that nobody has looked at is not done: 960×640 and 1440×900, light and dark, letters at 100 % and
150 %. CI keeps the pictures of every run as an artefact.

## What only one of the two can do

Window and command line are equal clients of the reader. These are the exceptions, and there should be a
reason for each new one.

| Only in the window | Why |
|---|---|
| drawing frames on a picture of the game | a terminal shows no pictures; there, the areas are written as numbers |
| recording a shortcut by pressing it | a terminal does not get to see the keys; there, it is typed |
| the first steps, the place of the panel, the word on closing, `--hidden` | they are about the window |
| opening the page of a source in the browser | there, `game show` prints its address |

| Only on the command line | Why |
|---|---|
| `locutura service` | runs the reader; the window only starts it |
| `locutura bench` | for those who want to know how well it works |
| `locutura game edit` | needs an editor in the terminal; the window has a field for everything in a profile, and saves and takes over the file itself |
| `--json` | for other programs |

## Where things are

| Place | Holds | May use |
|---|---|---|
| `src/model/` | the rules and the wording, as plain functions of what is known | `core`, `protocol` |
| `src/hub.rs` | what all pages share: what the reader has told us, and asking it | `model`, `client` |
| `src/client.rs`, `src/start.rs` | the socket; starting the reader | `protocol` |
| `src/bridge/` | the objects that QML uses | `hub`, `model` |
| `src/remembered.rs`, `src/single.rs`, `src/desktop.rs` | `window.json`; one window for each home; Linux desktops | |
| `src/testing/` | the pretend reader. Only with the feature `testing` | everything |
| `qml/controls/` | buttons, fields, name plates, footlights | `Theme` |
| `qml/panel/`, `qml/marking/`, `qml/pages/` | the panel, the marking of the text box, the window | controls, one bridge each |

**QML decides nothing**: no rules, no sums, no sorting. If a sentence says something about the reading, it
is in `model/`; only titles of buttons and headings are in QML.

### From the reader to a page

```text
socket ─► client (a thread that sleeps) ─► hub ─► "something has changed" ─► bridge ─► view ─► QML
```

`model::known::Known` remembers everything that the reader has said. Every page has a function
`view(&Known, …)` that makes a structure from it with exactly what the page shows, and a bridge that
offers this structure as its property `view`. When something changes, every bridge works out its view
again, and leaves the page alone if the result is the same. A bridge exists as long as its page does.

```rust
pub fn view(known: &Known) -> View { … }            // model/play.rs, with tests

shows_a_view!(qobject::Play);                       // bridge/play.rs
impl qobject::Play {
    fn current(&self) -> View { view(&hub().known()) }
    fn watch(&self, key: &QString) { … hub().send(Request::Watch { … }) }
}
```

```qml
Play { id: play }
Words { text: play.view.delay }                     // names stay as they are in Rust
Repeater { model: Rows { rows: play.view.targets } … required property var row … }
```

`Rows` keeps the objects of a list alive while it changes, by the field `key` of each row: focus and
scrolling survive. `tests/view_names.rs` finds names that QML asks for and no view has.

Nothing here polls, and nothing waits in the window's thread. `Hub::ask` comes back with the answer;
`Hub::set` changes a setting, which shows and counts at once; of a slider that is being dragged only the
newest place is sent.

### A new setting

It needs an item in `model/settings.rs`, whose key is its path in `Settings`, and words in `core/src/explained.rs`, which
the command line uses as well. Tests fail until it has both.

## A small program beside a large game

- `locutura-window --hidden` starts with nothing but the icon next to the clock, for those who want it to
  start together with the computer.
- Panel, window and marking are made when somebody opens them and are gone when they are closed. What is
  left is the icon next to the clock and a thread that waits for the shortcut.
- Qt draws with the processor, not with the graphics card: the card belongs to the game, and a driver that
  crashes under it does not take the panel along. `QT_QUICK_BACKEND=rhi` in the environment turns that around.
  It also means that there are no shaders: no blur, no soft shadows, no masks.
- The panel never takes the keyboard (`Qt.WindowDoesNotAcceptFocus`). Whoever works with the keyboard finds
  everything that it can do on the page *Play*.

Measured on two virtual cores without a graphics card, the development build on an X server, while an invented
game typed and spoke line after line:

| | Memory (proportional set size) | One core |
|---|---|---|
| nothing but the icon next to the clock | 37 MB | 0.05 % |
| the panel open | 49 MB | 0.7 % |
| the panel closed again | 49 MB, of which 15 MB are only ours | 0.05 % |
| the window open on the page *Play* | 53 MB | 0.8 % |

## On Linux

Wayland lets no program put a window above the others, and with KWin a game in full screen lies even above
windows that are kept on top. The games that can be read are X11 programs anyway. So on Wayland with an X
server we start with Qt's `xcb`, and the panel is a window that no window manager touches
(`Qt.X11BypassWindowManagerHint`): it places and moves itself and never gets the keyboard. All of it is in
`src/desktop.rs` and at the top of `Panel.qml`.

CI tries this on an X server with the window manager openbox, where the panel lies above a game in full screen.
**With Wayland, KWin or GNOME it has not been tried yet**, only its rules are tested. If a desktop differs:

- `QT_QPA_PLATFORM=wayland` turns the detour off, `QT_QPA_PLATFORM=xcb` insists on it. Whatever is set there
  is left alone.
- Qt's `xcb` needs the library `libxcb-cursor`: the package `libxcb-cursor0` on Debian and Ubuntu,
  `xcb-util-cursor` on Fedora, Arch and openSUSE. Without it we go on with Wayland, and the window says which
  package is missing. On a desktop that has only X11, Qt itself says so in the terminal and ends.

## Design

Locutura is the prompter in the theatre: somebody below the stage who lends a voice at the moment the line
is due.

- **The sign** is a caret, and a voice that comes out of it. `Mark` shows the caret alone while nobody speaks.
- **The line is set like in the game**: a name plate that stands on a text box. Every speaker has a colour,
  by their place in the cast, and it is only ever seen under their name.
- **The footlights** are the lower edge of that box. As many are lit as there are words said.
- **One lamp.** Its yellow means "here is the voice": the lamps, the word that is being said, the frame around the
  text, the page where one is. In the evening the main button of a page wears it too.
- **Petrol** like an old safety curtain, by day as the curtain on the left, in the evening everywhere. Both
  sets of colours were chosen, neither is worked out from the other. They are in `model/colours.rs`, and
  whoever writes one colour on another for the first time adds the pair to the tests there.
- **Shapes**: whatever stands or can be pressed is round above and nearly square below, like a footlight.
- **Letters**: Atkinson Hyperlegible Next, made for people who do not see well, and Grenze, half roman and
  half blackletter, for titles and names. Symbols are Lucide's, as a font. `scripts/build-window-assets.py`
  makes all of these files.
- **How we know** something about a character is said with a sign and a word: documented, inferred, your choice.
- **Words**: short and exact. *Text box*, *name*, *voice*, *line*; never OCR, TTS, region, overlay. The button
  says what it does. Errors say what happened and what to do.

## Tests

`src/model` is tested as plain functions. `tests/qml` runs the whole window without a screen against the
pretend reader, finds things by the names that a screen reader would say, and fails if Qt complains about
anything. `Stage.qml` has the words for it: `press("Pause")`, `see("Paused")`, `lastAsked("pause")`.

All of that can be right while nobody sees a window. `scripts/check-desktop.sh` looks at the screen itself, with
the real reader and the made-up game in full screen: whether each of the three windows is there and how large,
which lies above which, and who has the keyboard. With a folder as its argument it takes pictures of the whole
screen on the way.

```bash
cargo test -p locutura-window --test window -- Panel       # one group
```

`scripts/check.sh window` runs all of it, and `qmllint` and `qmlformat`; `scripts/check-qml.sh --fix` puts
the QML in order.
