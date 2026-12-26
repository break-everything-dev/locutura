# The command line

`locutura` can do what the window can, but for a few things that make no sense in a terminal
([the list](window.md#what-only-one-of-the-two-can-do)). `locutura --help` lists the commands, and `locutura COMMAND --help`
explains one.

```bash
locutura fetch                 # once: what is needed for reading
locutura fetch phonon          # once: the good voices
locutura play                  # reads the window in front that looks most like a game
locutura areas find --use      # while a line is on the screen: "yes, this is the text box"
locutura research "TITLE"      # who is in it, so that everybody gets a voice that suits them
locutura status --follow       # prints every line as it is said
locutura quit
```

`play` finds the text box by itself within a line or two, and keeps it after three lines that it could read well.
If you hear anything but the dialogue, or nothing at all, show it the box with `areas find --use`. `play` and
`status` tell you which of these steps are still open.

The reader runs in the background. Commands that need it start it and say so; `status`, `quit`, `stop`, `pause`,
`resume`, `skip`, `repeat` and `describe` do not. It goes on when the terminal is closed.

| | |
|---|---|
| Choosing a game | `play [--window TITLE] [--game PROFILE]`, `stop`, `targets` |
| While it runs | `status [--follow]`, `pause`, `resume`, `skip`, `repeat`, `describe`, `pace 1.3`, `volume 0.8` |
| Where to look | `areas find [--use]`, `areas show`, `areas set --text L,T,W,H --name L,T,W,H`, `areas set --no-name`, `areas try`, `areas picture FILE` |
| Profiles | `game list`, `show`, `edit`, `delete`, `import FILE`, `export PROFILE FILE` |
| Who is in it | `research TITLE [--take KEY]`, `research TITLE --question`, `research TITLE --answer FILE` |
| Voices | `cast`, `voice NAME --hear`, `--next`, `--woman`, `--man`, `--younger`, `--older`, `--set VOICE`, `--keep`, `--free`, `--pitch N`, `--pace N`, `engines`, `voices`, `say TEXT` |
| What is known about them | `person NAME`, `--gender`, `--age`, `--also NAMES`, `--manner WORDS`, `--not-manner WORDS`, `--tells-the-story`, `--remove` |
| Pronunciation | `words`, `words WORD SOUNDS`, `words WORD --hear`, `words WORD --forget` |
| Files | `downloads`, `fetch [NAME…]`, `discard NAME` |
| Settings | `settings`, `settings KEY`, `settings KEY VALUE`, `key set`, `devices`, `hosts` |
| The reader | `service [--silent]`, `bench`, `quit`, `uninstall [--keep-profiles]` |

**Areas** are four numbers from 0 to 1: left, top, width and height in parts of the picture, so that they fit
every resolution. `areas picture game.png` saves a picture to measure them on, and `areas try` says what would be
read there.

**Numbers**: the pace goes from 0.5 to 3, and 1 is usual. The volume goes from 0 to 1; `80` and `80%` mean 0.8.

**Settings** have the names that `settings` prints, such as `reading.press_next`. `settings reading.press_next` says what
that one does and what it can be. The words are in `crates/core/src/explained.rs`, and the window uses the same.

**People**: what you say about somebody with `person` counts more than what was looked up, and brings them a voice that
suits it, unless you have chosen one. `person narrator --tells-the-story` takes back that somebody of the cast does.

**`fetch`** asks no questions and works without a terminal. Without names it takes what nothing works without. If you
name something that is here, it is checked and repaired.
What came with the program is there already and cannot be discarded.

**`bench`** plays a made-up game to the reader for two to four minutes and says how long you wait for the voice, how
many words are lost and what it costs. `--auto 1500` lets the game go on by itself, `--moving` moves the picture
behind the text, `--light` reads with the small network.

## For other programs

With `--json` every answer is one line of JSON, the same object that comes over the socket
(`crates/protocol/src/lib.rs`). `status --follow --json` prints everything that happens, as it happens.

| Ends with | When |
|---|---|
| 0 | it worked |
| 1 | it did not; the reason is on the error output |
| 2 | the command makes no sense |
| 3 | the reader is not running, and the command does not start it |

## Uninstalling

`locutura uninstall` lists what it will delete, then asks: settings, profiles, fetched files, the log, and the
key of the assistant in the credential store of the system. It ends the reader and the window first. If the key cannot be
deleted, it says so. The program itself is removed the way it was installed.
