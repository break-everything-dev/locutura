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
| Where is ink? | `ink/` | marks strokes in the colour of the letters, finds lines, and gaps in them | 0.3 to 1.1 ms |
| Is it the same page? | `page/turn.rs` | compares ink with the ink that is known | nothing |
| What is complete? | `page/line.rs` | a piece ends at a sure blank with more ink behind it, at the end of its line, or when the text rests | nothing |
| Is there no letter at all? | `ink/marks.rs`, `box_reader/signs.rs` | tells "..." and "!?" by their shape | nothing |
| What does it say? | `networks/recogniser.rs` | reads the piece | 8 to 25 ms |
| Is anything missing? | `box_reader/lessons.rs` | the detector looks at a page that is complete, 0.3 s after it has come to rest | 40 to 100 ms |

(Of one core, on a two-core test machine without a graphics card, for a box of 1180 x 190 pixels.)

Words are read in pairs where that costs nothing, because one word alone is harder to read. The last word of a
clause does not wait for a second one: a full stop, a comma, `!` or `?` with a blank behind it can be seen in the
ink, and a voice can go on there. A piece that begins with a single narrow letter is shown to the recogniser with
the word before it, because an "I" alone looks like a "1".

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

**What is known is doubted as long as nothing legible comes of it.** The first letters that the reader sees
may be those of the title of the game, and many games change their letters in the middle. So a page has to make
sense: the recogniser is sure of it, no word is thirty letters long, and there are gaps in the ink where blanks
were read. A page that does not is not said, because nonsense is worse than silence. Then the styles of earlier
pages are tried, which costs next to nothing, and after that the detector is asked again: soon at first, later
with pauses of up to ten seconds, but without end, and never twice for a picture that stays the same.

**Something may lie on the box**: a list of old lines, a menu for saving. If a game types its texts, whatever is
there all at once and in another place than the first line of a page is none. The look is empty then, and the line
is there again when the menu has gone.

The title of the game is not read either: one line in letters much larger than those of the line below it, on the very
first picture.

A short first line may be a name. It is believed to be one if it stands apart from the rest, or if there was
one in the same place on the page before. Reading a name aloud once does less harm than leaving out a line.

**A page without a single letter is a page too**: `...`, `!?` or `—`, also with quotation marks or brackets round it.
Visual novels are full of them, and whoever waits for the text would wait for ever. Dots are lower than any line, and
a recogniser that sees "!" without neighbours reads "1". So such pages never reach it: `ink/marks.rs` tells the marks
by their shape (nothing else has a dot standing under it), and `box_reader/signs.rs` believes them if they stand where
earlier pages began, for 0.3 s, and nothing else is near them but a sign for "next". Any number of dots is told as "…".

If there is no text for 20 seconds, or three pages can hardly be read, `BoxReader::trouble` says so.

## What the words promise

A `Look` comes only when something is new, and always holds the whole page as far as it has been read.

- A word that is still being typed never appears by halves. The last word of the page has `whole: false`,
  because nothing shows that it will not go on.
- `still` means that the ink has not grown for the time of three letters, 120 ms at least. If a text that is typed
  ends without a full stop or another mark, it gets 400 ms, because games stutter in the middle of words; and up to
  a second if this one has been seen to stand still for longer. A sign for "next" that blinks changes nothing.
- `fresh_page` comes from the ink, so the same words twice are two pages. A box that only blinks is none.
- `SeenWord::since` is the moment at which the last letter of the word appeared on the screen.

The reader wants every picture that differs, and one more look at the moment that `BoxReader::due` names.
If text runs over the edges of the box, `BoxReader::wider` proposes a larger one.

## The rest of the picture

`SceneWords` looks for sounds, titles, places and options, and leaves out what belongs to the program:

- **Rows of buttons**: three short labels beside each other, one of which is a word like "Save" or "Auto". Their
  place is remembered, so one of them alone, or misread, is not told either.
- **Menus and lists**: five labels at equal distances, four buttons in a list, nine texts or a page full of text.
  Then nothing at all is told, and what was there before counts as still there.
- **What stood there at the first look**, except for options.
- **Small words in the middle of the scene**, numbers, and single words that are read differently when a little
  more of the picture around them is shown: the spiral of a notebook looks like "story".

`AreaFinder` looks for the text box, or for a page full of text (`Proposal::is_page`). While a menu is shown it
proposes nothing. `find_better` keeps the areas that are used now as long as they hold the text and the name.

## How well it works

**Our own scenes** are meant to be harder than games are: 28 fonts, light on dark and dark on light, with
outlines, shadows and letters that fade in, on opaque and translucent boxes and on moving pictures with
specks and stripes and no box at all, typed at 20 to 120 letters a second and seen thirty times a second.
57 scenes that nobody had looked at while the rules were made, two pages each after a first one, 1693 words.
A mistake is a word that is wrong, too many or missing, counted as a listener would: what has been said
cannot be taken back.

| Behind the letters | small network | tiny network |
|---|---|---|
| An opaque box | 4 % | 6 % |
| A translucent box | 8 % | 14 % |
| No box, only a moving picture | 36 % | 40 % |
| **All** | **12 %** (6.6 wrong, 1.5 too many, 4.2 missing) | **17 %** (9.5, 2.3, 4.9) |
| Scenes without a mistake | 30 of 57 | 23 of 57 |
| Page turns noticed; false ones | 111 of 114; 4 | 111 of 114; 6 |
| From the last letter of a word to the word, median; 90 % | 0.11 s; 0.25 s | 0.11 s; 0.25 s |

The mistakes are not spread evenly. Most scenes have none or one, and a few have dozens, because the style
was learnt wrongly there. These are the ones worth looking at first.

**The made-up game** (see [mock-game.md](mock-game.md)), 24 pages, is closer to what games look like. With the
small network at most 0.4 % of the words are wrong in each of six looks (typed, all at once, dark on light
with serifs, letters that fade in, a moving picture behind a thin box, small and stretched). Every page is
noticed, every name is right but `???`, and the last word comes at most 0.16 s after the last letter (once 0.43 s,
when the reader corrected the colour it had learnt).
`cargo test` checks that, in CI as well.

**A real engine.** Films of a small game and of scenes of our own in Ren'Py 8.6, begun at the title menu, with the box
marked. (The films are not part of this repository.)

| | words right | too many |
|---|---|---|
| The sample game, 24 lines at 30 letters a second | 246 of 246 | 9 |
| The same, stopped at random for 0.1 to 0.3 s | 244 of 246 | 11 |
| The box drawn so far down that it holds the row of buttons | 246 of 246 | 9 |
| Other font, border, colour, no box, a moving picture, one after the other | 185 of 185 | 6 |
| Full HD, on a machine that made the game stop for up to 0.7 s | 193 of 196 | 3 |
| Full pages of text, area found by itself | 107 of 125 | 51 |
| Full pages of text, area given | 124 of 125 | 1 |

"Too many" is mostly a line that began before the letters were known and is given again as a whole, and a question that
the log of the game does not have. The row of buttons, the title menu, the history and the menu for saving are never
told, and all five options are.

**The rest of the picture**, judged on pages of our own that the rules had never seen:

| | |
|---|---|
| The text box is found from one complete page, and holds the text of five more | 97 % (usual), 90 % (a portrait on the left), 95 % (a box at the top) |
| The name plate is found | 100 %, 98 %, 92 % |
| Sounds written into the picture are read | 54 of 61 |
| Choices are read | 59 of 59 |
| Titles and captions are read | 40 of 40 |
| Words that are not there | none in 120 pictures |

Finding the box takes the detector about 0.1 s, once. A look at the whole scene takes about 0.14 s of one
core, so it has its own networks and belongs on a thread of its own with a low priority. The text box never
waits for it.

**Load.** The made-up game with a pause of 1.5 s after each page keeps one core busy for 8.5 % of the time with the
small network and for 4 % with the tiny one. That includes what is learnt on the first pages.

**Memory**: the process of the example below holds about 190 MB with the small network and 150 MB with the tiny one,
the detector and the program itself included.

## What a change must not make worse

| | small network | tiny network |
|---|---|---|
| Wrong, extra and missed words together, on fresh scenes | 12 % | 17 % |
| Page turns noticed | all | all |
| Wrong words in the made-up game, each look | 1 % | 3 % |
| A look at a changed picture without complete words | 2 ms | 2 ms |
| A look at a picture that has not changed | 0.1 ms | 0.1 ms |
| A complete page read more often than once | never | never |

## To try it

```bash
scripts/check-sight.sh                       # reads the made-up game; fetches the networks the first time

# A folder of pictures, of the made-up game or of any other: what was understood when, and what it cost.
cargo run --release -p locutura-testkit --bin mock-game -- --headless frames --every 33
export LOCUTURA_MODELS=~/.cache/locutura-sight
export LOCUTURA_ONNXRUNTIME=~/.cache/locutura-sight/libonnxruntime.so.1.32.0
cargo run --release -p locutura-sight --example read_frames -- frames
```

At the level `debug`, the reader says in the log what it learns and why it takes a page for a new one.

## Known limits

- **Fonts with odd gaps.** Where a blank is hardly wider than the gaps between letters, or a gap after `f`
  or `l` is as wide as a blank, two words run together or one falls apart. This is the most common mistake
  that is left.
- **Menus on top of the box in games that show their texts all at once.** Nothing tells them from a page there.
- **The first two lines of a page full of text** are taken for a box at the top of the screen.
- **The first page.** Until it is complete, sizes and colours are guesses. Handwriting and pixel fonts may
  be misread on it.
- **Dots.** `...` is sometimes read as `..`. A page of nothing but dots is not seen before the reader knows the letters
  of the game from another page, nor where no page has begun before. If the same person is silent twice in a row, and
  the game shows its texts all at once, the two pages look the same.
- **A marked word** is missed the first time its colour appears, until the page is checked.
- **Text without a box** on a picture that has the colour of the letters loses words where they cross.
- **Centred lines, coloured words, pages that fill the screen and names inside the box** are covered by tests
  with drawn letters only. How well they are read in real fonts has not been measured.
- **Capitals only and handwriting with joined letters** have not been measured.
- **Japanese**: read in pieces while it is typed, which end at the last letter that is certainly complete.
  Tested with drawn letters, not measured with real fonts. The tiny network does not know the syllables.
- **Upright writing** from top to bottom is not read.
- **Turned words** in the scene are read up to 30 degrees.
