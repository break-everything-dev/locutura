# The command line

`locutura` can do everything that the window can. `locutura --help` lists the commands, and `locutura COMMAND --help`
explains one.

```bash
locutura fetch                 # once: what is needed for reading
locutura fetch phonon          # once: the good voices
locutura play                  # reads the window in front that looks most like a game
locutura status --follow       # prints every line as it is said
locutura quit
```

The reader runs in the background. Commands that need it start it and say so; `status` and `quit` do not. It goes
on when the terminal is closed.

| | |
|---|---|
| Choosing a game | `play [--window TITLE] [--game PROFILE]`, `stop`, `targets` |
| While it runs | `status [--follow]`, `pause`, `resume`, `skip`, `repeat`, `describe`, `pace 1.3`, `volume 0.8` |
| Where to look | `areas find [--use]`, `areas show`, `areas set --text L,T,W,H --name L,T,W,H`, `areas try`, `areas picture FILE` |
| Profiles | `game list`, `show`, `edit`, `delete`, `import FILE`, `export PROFILE FILE` |
| Who is in it | `research TITLE [--take KEY]`, `research TITLE --question`, `research TITLE --answer FILE` |
| Voices | `cast`, `voice NAME --hear`, `--next`, `--woman`, `--man`, `--younger`, `--older`, `--set VOICE`, `engines`, `voices`, `say TEXT` |
| Files | `downloads`, `fetch [NAME…]`, `discard NAME` |
| Settings | `settings`, `settings KEY`, `settings KEY VALUE`, `key set`, `devices`, `hosts` |
| The reader | `service [--silent]`, `quit`, `uninstall [--keep-profiles]` |

**Areas** are four numbers from 0 to 1: left, top, width and height in parts of the picture, so that they fit
every resolution. `areas picture game.png` saves a picture to measure them on, and `areas try` says what would be
read there.

**Settings** have the names that `settings` prints, such as `reading.press_next`. Switches take `true` and `false`.
`reading.on_next` takes `stop`, `finish_sentence` and `finish_all`; `scene.describe` takes `on_request` and `on_change`;
`assistant.kind` takes `none`, `ollama` and `compatible`; `window.theme` takes `system`, `light` and `dark`.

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
key of the assistant in the credential store of the system. The program itself is removed the way it was installed.
