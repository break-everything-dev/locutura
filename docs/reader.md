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

Only while the text box is at rest is the whole picture looked at: at once, once more after 0.3 s to be sure,
then every second and later every four, and only if it has changed. What is found is said by the narrator behind
the line that is on the screen, or before the next one if the box is empty, and it is cut together with that line.

If "next" is to be pressed, that waits until the picture has been looked at twice. Otherwise Enter
would take the first option of a choice that nobody has seen.

## The life of a game

1. **Chosen.** The profile that knows the program or the title is used, or a new one is made.
2. **The text box.** What a person has approved is not searched for again. Otherwise it is read at the old place, if
   there is one, and searched for meanwhile: two pictures have to give the same result. Often nobody speaks on the
   first page, so the name plate is looked for on later pages as well, up to twenty times.
3. **Minimised.** `trouble` says so; two looks a second until it is back.
4. **Closed.** The voice falls silent and the reader waits for the next window.

After five seconds without anything to say, the sound card is sent to sleep. It is woken by the first letters of
the next line.

## Engines

The one from the settings speaks, or the best one that is ready. If it cannot be opened, the next best one takes
over and `trouble` says why. What only has to be fetched is not a trouble: `Engines` and `Downloads` say it, so that
clients can offer to do it.

## Files

| Where | What |
|---|---|
| beside the program | ONNX Runtime (`onnxruntime.dll`, `libonnxruntime.so`), if the installer has brought it |
| `models/onnxruntime` in the data folder | the same, if it was fetched. That is for those who build Locutura themselves |
| `models/…` | networks and voices |
| `profiles`, `settings.toml` | [profiles.md](profiles.md) |
| `reader.lock` | keeps a second reader away from the same files |
| `locutura.log`, `locutura.old.log` | warnings, at most 1 MB together. `LOCUTURA_LOG=off`, `info` or `debug` changes how much |

Nothing is fetched unless a client asks for it. Every file is pinned by revision and SHA-256
(`downloads/list.rs`) and has its name only after it has been checked. What has come before the connection broke is
kept. ONNX Runtime comes out of Microsoft's package for NuGet, of which only the part with the library for this system
is fetched: 7 MB on Windows instead of 184.

The log never contains the text of a game, the title of a window or a path, unless somebody asks for `debug`.

## The socket

One JSON object in each line, as `crates/protocol` describes. The first letter has to be `Hello` with the right
version. Only the current user can connect: on Windows the pipe has rights for nobody else, elsewhere the
socket has the mode 0600. A client that lets 256 lines lie about is given up.

## Rehearsals

`reader::rehearsal` puts a made-up world around the real thing: the [made-up game](mock-game.md) as a window,
somebody who knows what is written on it, a voice that hums, and a simulated clock. The tests in `src/tests.rs`
play whole scenes that way, always with the same result, and a minute takes a moment. `tests/whole_reader.rs`
runs all threads and the socket at true speed.
