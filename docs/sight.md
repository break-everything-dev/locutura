# Reading the text box

How `crates/sight` turns pictures into words while the game is still typing, what that costs, and where it
errs. What becomes of the words is told in [following.md](following.md).

## Why not simply recognise the box again and again?

Because of the two things that matter most here: the load beside a running game, and the delay. A box with
three lines takes a good recogniser about 60 ms of one core. At thirty pictures a second that would be two
cores for nothing but the text, and half of the answers would end in half a word.

So the pixels are asked first, because they answer for almost nothing where the ink is and whether it still
grows. The network reads **every word once, as soon as it is complete**.

| Step | Where | What it does | Cost |
|---|---|---|---|
| Is anything different? | `box_reader/watch.rs` | compares some rows with the picture before | 0.02 ms |
| Where is ink? | `ink/` | marks strokes in the colour of the letters, finds lines, and gaps in them | @LOOK@ ms |
| Is it the same page? | `page/turn.rs` | compares ink with the ink that is known | nothing |
| What is complete? | `page/line.rs` | a piece ends at a sure blank with more ink behind it, at the end of its line, or when the text rests | nothing |
| What does it say? | `networks/recogniser.rs` | reads the piece | 8 to 25 ms |
| Is anything missing? | `box_reader/lessons.rs` | the detector looks at a page that is complete, 0.2 s after it has come to rest | 40 to 100 ms |

(Of one core, on a two-core test machine without a graphics card, for a box of 1180 x 190 pixels.)

**Why the detector is not in the fast path.** It is the usual first step of text recognition: a network that
draws a rectangle around every line. It costs more than all the reading, and while a game types it is asked
the same question thirty times a second. It earns its keep where nothing is known yet: it shows on the first
page where letters are, and from them the reader learns what the ink looks like. On later pages it checks.
After ten pages without news it only looks at every fourth.

## What is learnt about a game

Nobody has to set anything. From the first page the reader takes the size of the letters, their colour, that
of their outline if they have one, how wide a blank is, whether the script has blanks at all, and what else
is in the box: a menu, a name. All of it is checked on complete pages, and learnt anew if it no longer fits.
A second colour (a marked word) is missing the first time and seen from then on.

A short first line may be a name. It is believed to be one if it stands apart from the rest, or if there was
one in the same place on the page before. Reading a name aloud once does less harm than leaving out a line.

If there is no text for 20 seconds, or three pages can hardly be read, `BoxReader::trouble` says so.

## What the words promise

A `Look` comes only when something is new, and always holds the whole page as far as it has been read.

- A word that is still being typed never appears by halves. The last word of the page has `whole: false`,
  because nothing shows that it will not go on.
- `still` means that the ink has not grown for the time of three letters, 120 ms at least. A sign for "next"
  that blinks does not change that.
- `fresh_page` comes from the ink, so the same words twice are two pages. A box that only blinks is none.
- `SeenWord::since` is the moment at which the last letter of the word appeared on the screen.

The reader wants every picture that differs, and one more look at the moment that `BoxReader::due` names.
If text runs over the edges of the box, `BoxReader::wider` proposes a larger one.

## How well it works

**Our own scenes.** 60 pages with 28 fonts, light on dark and dark on light, with outlines, shadows and
letters that fade in, on opaque and translucent boxes and on moving pictures without any box, typed at 20 to
120 letters a second and seen thirty times a second. "Wrong", "extra" and "missed" are parts of all words,
counted as a listener would: what has been said cannot be taken back.

@TABLE@

**The made-up game** (see [mock-game.md](mock-game.md)), 24 pages, small network: 0.4 to 0.7 % of the words
wrong in each of six looks (typed, all at once, dark on light with serifs, letters that fade in, a moving
picture behind a thin box, small and stretched), every page noticed, every name right but one (`???`).

**The rest of the picture**, judged on pages of our own that the rules had never seen:

| | |
|---|---|
| The text box is found from one complete page, and holds the text of five more | 97 % (usual), 87 % (a portrait on the left), 93 % (a portrait on the right, a box at the top) |
| The name plate is found | 100 %, 97 %, 97 %, 87 % |
| Sounds written into the picture are read | 32 of 33 |
| Choices are read | 28 of 29 |
| Titles and captions are read | 20 of 20 |
| Words that are not there | none in 60 pictures |

Finding the box takes the detector about 0.1 s, once. A look at the whole scene takes about @SCENE@ s of one
core, so it has its own networks and belongs on a thread of its own with a low priority. The text box never
waits for it.

**Memory**: @MEMORY@

## What a change must not make worse

| | small network | tiny network |
|---|---|---|
| Wrong, extra and missed words together, on fresh scenes | @SUMS@ | @SUMT@ |
| Page turns noticed | all | all |
| Wrong words in the made-up game, each look | 1 % | 3 % |
| A look at a changed picture without complete words | 2 ms | 2 ms |
| A look at a picture that has not changed | 0.1 ms | 0.1 ms |
| A complete page read more often than once | never | never |

## To try it

```bash
scripts/sight-models.sh ~/sight-models       # fetches 27 MB of networks, and ONNX Runtime on Linux
export LOCUTURA_MODELS=~/sight-models LOCUTURA_ONNXRUNTIME=~/sight-models/libonnxruntime.so
cargo test --release -p locutura-sight -- --ignored --nocapture

# A folder of pictures, of the made-up game or of any other: what was understood when, and what it cost.
cargo run --release -p locutura-testkit --bin mock-game -- --headless frames --every 33
cargo run --release -p locutura-sight --example read_frames -- frames
```

At the level `debug`, the reader says in the log what it learns and why it takes a page for a new one.

## Known limits

- **Fonts with odd gaps.** Where a blank is hardly wider than the gaps between letters, or a gap after `f`
  or `l` is as wide as a blank, two words run together or one falls apart. This is the most common mistake
  that is left.
- **The first page.** Until it is complete, sizes and colours are guesses. Handwriting and pixel fonts may
  be misread on it.
- **Dots.** `...` is sometimes read as `..`. A page of nothing but dots is not seen at all.
- **A marked word** is missed the first time its colour appears, until the page is checked.
- **Text without a box** on a picture that has the colour of the letters loses words where they cross.
- **Centred lines, coloured words, pages that fill the screen and names inside the box** are covered by tests
  with drawn letters only. How well they are read in real fonts has not been measured.
- **Capitals only and handwriting with joined letters** have not been measured.
- **Japanese**: read in pieces while it is typed, which end at the last letter that is certainly complete.
  Tested with drawn letters, not measured with real fonts. The tiny network does not know the syllables.
- **Upright writing** from top to bottom is not read.
- **Turned words** in the scene are read up to 30 degrees.
