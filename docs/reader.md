# The reader

`crates/reader` is what runs while you play. It has no window; the window and the command line are its clients.

## Threads

```
             pictures            looks             lines             sound
   game ───► eyes ─────────────► desk ───────────► voice ──────────► loudspeaker
              ▲                  │ ▲ ▲                                   │
              └── where to look ─┘ │ └────── what is being heard ────────┘
                                   │
      scene (the whole picture) ───┤
      clerk (files), errands ──────┤
      clients, shortcuts ──────────┘
```

| Thread | Does | Is woken by |
|---|---|---|
| **eyes** | takes pictures of the text box and reads them | its own clock: 30 times a second while the game types, 10 times otherwise |
| **desk** | owns everything that changes, and decides | whatever comes in, and the moment that something is due |
| **voice** | makes the sound of one line after the other; meanwhile makes voices ready | an order |
| **sound** | owns the loudspeaker, opens another one if it goes | an order; twice a second while sound is on |
| **scene** | looks for words outside the text box, and for the box itself | an order |
| **clerk** | reads and writes files, one after the other | an order |
| **errand** | one question to the internet, one press of "next"; there are as many as are needed | made for it |
| two for each client | read its letters, write to it | the socket |

Eyes and voice are *punctual*, the others work in the *background* ([platform.md](platform.md)).

**The desk never waits.** Whatever takes longer than a moment is given away with `Desk::later`, together with
what follows from it. That is why nothing in it needs a lock, and why a slow disk or a language model that
thinks for a minute holds up no line.

**Nobody asks whether something has happened**, but for the eyes, whose look at a window that has not changed
takes a few microseconds, and the thread with the loudspeaker. The core says when something is due although nothing comes in: that a
text is complete (`Follower::due`), that "next" is to be pressed (`Pacing::due`). `Desk::due` is the earliest of all of them.

## From a look to a sound

1. A `Look` goes through `Follower`, `Attribution` and `Pacing`, as [following.md](following.md) describes.
2. Somebody whom the profile does not know gets a voice on the spot, and the profile is saved.
3. `Mouth` numbers what is ordered and keeps it until it has been heard. If the loudspeaker is unplugged in the
   middle, all that was not heard to its end is said again on the next one.
4. The silence after a line belongs to it: 300 ms after a sentence, 120 ms after a comma, and 160 ms more before
   somebody else speaks. It goes through the pace changer, so it becomes shorter as well.

**The delay** in `Status` counts from the picture in which the last letter of a clause first stood until its first
sample leaves the mixer. Only clauses count that are said into silence, because nobody waits for the others, and
not those on the first page, while the letters of the game are still being learnt. It is the middle of the last nine.

**The word** that is being said is an estimate from the length of the sound. No engine tells.

## The second pass

Only while the text box is at rest, or empty for 0.6 s, is the whole picture looked at: at once, once more after 0.3 s to be sure,
then every second and later every four, and only if something outside the text box has changed: a mark that
blinks in the box is no reason. If the player wants every new scene described, this is when it is noticed. What is found is said by the narrator behind
the line that is on the screen, or before the next one if the box is empty, and it is cut together with that line.

If "next" is to be pressed, that waits until the picture has been looked at twice. Otherwise Enter
would take the first option of a choice that nobody has seen. For that reason the picture is looked at even if the
player does not want to hear what stands in it, and also for `reading.choices` alone. If none of these wants it, nobody
looks, and nobody is woken for it.

## The life of a game

1. **Chosen.** The profile that knows the program or the title is used, or a new one is made.
2. **The text box** is searched for until two pictures give the same result. From then on the question is only whether
   there is a better one, and it is asked rarely: with each new line while there is no name plate, up to twenty times;
   when the box has been empty for a second, then after two and every four, if the picture is another one; and when a
   text goes on after it was complete. After three different lines that could be read well the box is `proven`: it is
   remembered, and only given up if it is empty while text stands somewhere else. What a person has approved is
   never given up.
3. **Moving it** is done between two lines, never in the middle of one, or, if the box only grows, when all that
   stands in it has been said. It never grows over the name plate.
4. **A page** of text that fills the picture is read for as long as it is there, in no box and with no plate. The
   profile does not change.
5. **Another size** of the window counts when it has stayed for 0.3 s. The letters are learnt again, but a line that is
   being said goes on.
6. **Minimised.** `trouble` says so; two looks a second until it is back.
7. **Closed.** The voice falls silent and the reader waits for the next window. Whether the window is still there is
   asked every second, also while there is no text box yet and no network to read with.

After five seconds without anything to say, the sound card is sent to sleep. It is woken by the first letters of
the next line.

## When something fails

Every thread catches what goes wrong in it, at its top (`guard.rs`). The log says in which file and line, never
the message, because that may contain what stands in the game. Then the thread goes on with a new engine, a new
reader for the box or the next order, and `trouble` says so until it has worked again. The line that brought the
voice down is given up; the next one is said. Only if the desk itself fails does the reader end. The window starts it
again.

## Engines

The one from the settings speaks, or the best one that is ready. If it cannot be opened, the next best one takes
over and `trouble` says why. What only has to be fetched is not a trouble: `Engines` and `Downloads` say it, so that
clients can offer to do it.

## Files

| Where | What |
|---|---|
| `files/…` beside the program | what came with it, a folder for each package: `onnxruntime`, `reading`, `phonon`. Nothing is written there |
| `models/…` in the data folder | the same packages, if they were fetched, laid out in the same way |
| `profiles`, `settings.toml` | [profiles.md](profiles.md) |
| `reader.lock` | keeps a second reader away from the same files |
| `locutura.log`, `locutura.old.log` | warnings, at most 1 MB together. `LOCUTURA_LOG=off`, `info` or `debug` changes how much |

A download of Locutura brings all packages along, so it works without the internet. Those who build it themselves
fetch them with `locutura fetch onnxruntime reading phonon`. To pack them, set `LOCUTURA_HOME` to an empty folder,
fetch, `locutura quit`, and copy the folders in `models` to `files`.

Nothing is fetched unless a client asks for it. Every file is pinned by revision and SHA-256
(`downloads/list.rs`) and has its name only after it has been checked. Which files have been, and against which sum,
stands in `SHA256SUMS` in the folder of the package, so a newer Locutura sees at once what it has to fetch. Whoever
fetches something that is here already has all of it read again, and what is damaged replaced; if it came with the
program, the new one lies in the data folder and is used instead. What has come before the connection broke is
kept. ONNX Runtime comes out of Microsoft's package for NuGet, of which only the part with the library for this system
is fetched: 7 MB on Windows instead of 184.

The log never contains the text of a game, the title of a window or a path, unless somebody asks for `debug`.

## ONNX Runtime is silenced

Since version 1.31 Microsoft's library reports to its maker unless it is told not to: the processor, the memory and the
system of the computer, on Linux over the internet together with an identifier that it leaves in
`~/.cache/Microsoft/DeveloperTools`, on Windows through the diagnostics of the system. The function that switches this
off comes too late for the first report. What comes in time are two names in the environment, `locutura_onnx::SILENCE`,
which `main` sets before there is a second thread. Without them `Runtime::open` refuses to open the library, and
`scripts/try-package.sh` runs the finished package as on any computer and looks for traces. The library itself stays
silent on build servers, so nothing else would notice.

## The socket

One JSON object in each line, as `crates/protocol` describes. The first letter has to be `Hello` with the right
version. Only the current user can connect: on Windows the pipe has rights for nobody else, elsewhere the
socket has the mode 0600. `door.rs` in that crate is the only place where doors are opened and knocked at. A client that lets 256 lines lie about is given up, and at most 32 are let in at the same
time. When the reader ends it closes the door first, and the next one waits up to two seconds for that.

On Windows everybody can make a pipe with any name, also one that a client of somebody else will look for. So before a
client says a word, it asks Windows whom the pipe belongs to, and hangs up if that is not the user it runs for. The key
of an assistant goes over this line.

The window has a door of its own, at the same address with `-window` behind it. Whoever knocks there and says nothing
brings the window to the front; `leave` asks it to end, which `locutura uninstall` does.

## What it costs

`locutura bench` plays the made-up game to the whole reader at true speed, with the real networks and voices,
and measures. Nothing but the window and the loudspeaker is made up, and drawing the game is not counted. On a two-core
test machine without a graphics card, with somebody who listens to every line before going on:

| | Phonon, large network | Chotu, small network (`--engine chotu --light`) | Budget |
|---|---|---|---|
| From the last letter of a clause to its first sound | 204 to 228 ms in three runs, nine of ten below 292 | 166 ms, nine of ten below 207 | 250 |
| Missed, wrong or extra words, of 290 | 0 | 0 | |
| While it plays | 19 % of one core | 6 % | 35 %, 12 % |
| While nothing happens | 0.2 % | 0.2 % | 0.5 % |
| While the box is empty, as on a title screen | 0.1 % | 0.8 to 1.1 %, see below | 0.5 % |
| Memory | 230 to 253 MB | 122 MB | 450 MB, 150 MB |

In auto-play over a picture that moves, where the voice never stops, it is 31 % of one core.

Chotu's figure for an empty box is above the budget because one last look at the whole picture, and what is said about
it, falls into the fifteen seconds that are measured. Before and after that it is about 0.3 %, as at rest.

Of these about 60 are Phonon's, whose first tenth of a second is silence that has to be computed and is
thrown away, and 25 those of resampling, mixing and the sound card's rhythm. The rest is certainty: the next letter has
to come behind the blank, and the ink has to stand still for 50 ms.

`scripts/check-whole.sh` measures the same, then has the installed program read the game from its real window. CI does
that on Windows and on Linux.

## Rehearsals

`reader::rehearsal` puts a made-up world around the real thing: the [made-up game](mock-game.md) as a window,
somebody who knows what is written on it, a voice that hums, and a simulated clock. The tests in `src/tests.rs`
play whole scenes that way, always with the same result, and a minute takes a moment. `tests/whole_reader.rs`
runs all threads and the socket at true speed.
