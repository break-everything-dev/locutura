# Profiles

A profile is everything that Locutura remembers about a game: where to look, who speaks, and with which
voice. It is one text file for each game, in TOML, meant to be read, changed and passed on. There is no
sound in it, no picture, and nothing about you.

## Where they are

| | Profiles | Settings |
|---|---|---|
| Windows | `%LOCALAPPDATA%\locutura\profiles` | `%LOCALAPPDATA%\locutura\settings.toml` |
| Linux | `~/.local/share/locutura/profiles` | `~/.config/locutura/settings.toml` |
| With `LOCUTURA_HOME` set | `profiles` in that folder | `settings.toml` in that folder |

To pass a profile on, copy the file. To use one from somebody else, put it into the folder. The commands
for import and export do the same, and find a free name.

## An example

The game and everybody in it are invented.

```toml
title = "Lantern Harbour"
programs = ["LanternHarbour.exe"]
told_by = "shirase-minori"
setting = { value = "Mystery and drama, at a school in present-day Japan. From 2009, about 40 hours long.", basis = "documented", why = "Put together from what VNDB lists." }
voiced = { value = "none", basis = "documented", why = "No edition that VNDB knows about has voices." }
narrator = [{ engine = "phonon", voice = "NbpkqMVS3CJeq2j8", shift = 0.0, pace = 0.98, chosen_by_player = false }]

[areas]
text = { left = 0.1, top = 0.72, width = 0.8, height = 0.25 }
name = { left = 0.1, top = 0.66, width = 0.2, height = 0.06 }
approved = true

[[cast]]
id = "shirase-minori"
name = "Shirase Minori"
aliases = ["白瀬 みのり", "Minorin"]
gender = { value = "female", basis = "documented", why = "VNDB lists it." }
age = { value = "teen", basis = "player" }
manner = [
    { value = "quiet", basis = "documented", why = "VNDB lists ‘Quiet’." },
    { value = "kind", basis = "documented", why = "VNDB lists ‘Kind’." },
]
weight = 80
voices = [{ engine = "phonon", voice = "Bla6SbVMczYnOhfK", shift = 0.5, pace = 1.02, chosen_by_player = true }]
```

## What the words mean

| Word | Meaning |
|---|---|
| `title` | the title, as people write it. Windows are recognised by it |
| `programs` | file names of the game's programs, without folders. They count more than the title |
| `areas` | the text box and the name plate, in fractions of the picture, so that they fit every resolution. `approved` means that a person has checked them; they are not searched for again. `proven` means that three different lines were read well there; then nobody searches either, but the player is still asked |
| `setting`, `voiced` | what sort of story it is; whether the game has voices of its own: `none`, `partial`, `full` |
| `narrator` | the voice that tells the story, one for each engine |
| `told_by` | the `id` of whoever tells the story, if it is one of the characters |
| `cast` | everybody who speaks |
| `words` | how words are pronounced: `{ word = "Shirase", sounds = "shee-RAH-seh" }` |
| `sources` | where the knowledge comes from, and under which licence |

And in `cast`:

| Word | Meaning |
|---|---|
| `id` | never changes, whatever the name does. Made from the name once |
| `name`, `aliases` | how the game writes the name, and other names for the same person |
| `gender`, `age` | `female`, `male`, `unknown`; `child`, `teen`, `young`, `middle`, `old` |
| `manner` | words about the way of speaking and the temper. [casting.md](casting.md) says which ones are heard |
| `weight` | who matters: 100 the protagonist, 80 main characters, 40 side characters, 10 and less the rest |
| `voices` | the voice on each engine: `shift` in semitones, `pace` compared with everybody else |

Knowledge has a `basis`: `player`, `documented`, `inferred` or `default`, and `why` gives the reason. What is
marked `player`, and a voice with `chosen_by_player = true`, no program changes. If you change something by
hand, mark it like that.

## Rules

- **The name of the file is the name of the profile.** It is made from the title once, with letters of any
  script. If there is such a file already, a number is added.
- **A file is replaced in one step.** A power cut leaves the old one or the new one.
- **A file with a mistake is reported, with the line, and never written over.**
- **What Locutura does not know, it ignores**, so a profile from a newer version works. It is gone once the
  profile is saved again, and so are comments. In `settings.toml` both stay.
- **Which profile fits a window?** The one that knows its program; among several, the one whose title is
  in the title of the window. Programs that play many games are told apart by the title alone: browsers,
  emulators, and engines whose program has the same name in every game (`game.exe`, `renpy.exe`, `nw.exe`,
  `BGI.exe`, …). So the title of such a profile should be something that always stands in the title of the
  window. An emulator that does not name the game there needs to be told: choose the profile by hand.

## Files from strangers

A profile is read with suspicion, and refused with a sentence that says why, if it

- is larger than 2 MB, has more than 1000 characters, or texts that are much longer than they need to be,
- names a voice, an engine or a program with a folder in it,
- names a source whose address is not a web page,
- contains control characters or signs that turn the direction of a text around.

There is nothing in a profile that could be executed. What it can do is to give somebody a silly voice.
