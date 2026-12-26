# Locutura

**Gives a voice to games that have none.**

*Locutura* is Latin for "about to speak".

Some of the best stories in games are never spoken. Locutura watches the text box, reads the words while the
game is still typing them, works out who is speaking, and says the line in that character's own voice. So
nobody has to ask any more whether a game has voice acting.

It is made for visual novels, and it reads anything else on the screen that is only a picture to other screen
readers.

![The panel over a game](docs/images/panel.png)

## What it does

- **Speaks before the line is finished.** The first words are read while the rest is still being typed. No word
  is said before it is certain.
- **A cast, not a voice.** Everybody who speaks gets a voice of their own that suits them and stays the same,
  today and after a month. Do not like one? Shift+F1, another voice, back to the game.
- **Knows whom it is dealing with.** Name the game, and Locutura looks up who is in it, how old they are and how they
  speak, without spoilers. It also tells you whether the game has voices already.
- **Leaves the computer to the game.** The graphics card is not used. While nothing moves in the text box, nothing
  is computed.
- **At your pace.** Click on, and the voice stops at once. Let the game play by itself, and the voice keeps up. Or let
  Locutura press "next" when a line has been spoken. The speed changes in the middle of a word if you like.
- **Sees more than the text box.** Sounds that are written into the picture ("CRASH"), places, chapter titles and
  choices are read when nobody is speaking.
- **Works without the internet.** The voices are part of the download, and what is read to you stays on your computer.
  Only if you look a game up is its title sent, and only an assistant that you have set up yourself gets pictures.
- **A window or a terminal.** What one can do, the other can do as well.

![What is being said, and by whom](docs/images/play.png)

## Start

**Windows 10 or 11**, 64 bit. Download the archive from the
[releases](https://github.com/break-everything-dev/locutura/releases), unpack it where it may stay, and start
`locutura-window.exe`. The program is not signed, so Windows asks the first time: *More info*, *Run anyway*.

**Linux**: the same with the archive for Linux and `./locutura-window`. It reads games that run in X11 or XWayland,
which includes everything that runs through Proton or Wine. It needs `libxcb-cursor` (Fedora: `xcb-util-cursor`,
Debian and Ubuntu: `libxcb-cursor0`).

Then:

1. Start your game **in a window or in borderless full screen**. Windows gives nobody a picture of games in exclusive
   full screen.
2. Choose it in Locutura.
3. Show Locutura where the text box is. It makes a proposal; pull the frame if anything is cut off.

![Showing where the text box is](docs/images/marking.png)

Or in the terminal: `locutura play`, and see [docs/cli.md](docs/cli.md).

| While you play | |
|---|---|
| Shift+F1 | the panel over the game |
| Shift+F2 | pause, go on |
| Shift+F3 | say it again |
| Shift+F4 | skip the rest of the line |
| Shift+F6, Shift+F7 | slower, faster |
| Shift+F8 | describe the picture, if you have [a model that can see](docs/research.md#the-assistant) |

All of them can be changed. Ctrl is not used because it skips text in most visual novels.

## Good to know

- **The voices are made by a computer.** They are clear and lively, but they do not act: nobody sobs or whispers.
- **English.** The text box is also read in other Latin scripts and in Japanese, but the good voices speak only English.
  For other languages there are the voices that Windows brings along.
- **Reading is good, not perfect.** Plain text in a box is read nearly without mistakes. Handwritten and pixel fonts, and
  text that stands on a moving picture without any box, are harder. [docs/sight.md](docs/sight.md) has numbers.
- **The first line or two** of a new game may come late: that is when Locutura learns where the text is and what the
  letters look like. Once you have confirmed the text box, it starts at once.
- **It is new.** It has been tried with games made in Ren'Py and with a made-up one, not yet with every engine there is. If a
  game is read badly, an [issue](https://github.com/break-everything-dev/locutura/issues) with its name and a picture of its
  text box helps.
- **A thin yellow line** around the game is drawn by Windows while a program looks at a window. Windows 11 can be told not to:
  *Settings*, *Privacy & security*, *Screenshot borders*.
- **Look the game up when Locutura offers to.** Before that it only knows names, and has to guess who is a woman and who
  is a man.
- **Whole pages of text**, as some games have them, are read, but the first one with gaps, and by the narrator alone.
- **It never touches the game.** Nothing is loaded into it or read from its memory; Locutura only looks at the window.
- **What it costs**, measured on two cores of a server without a graphics card: from the last letter of a clause to its first
  sound about 0.2 seconds, and up to one if other programs keep both cores busy; 12 to 19 % of one core while a game types and somebody speaks, 0.2 % while nothing moves;
  about 250 MB of memory. For weak computers there is a lighter way of reading and a lighter voice, with 6 % and
  120 MB. `locutura bench` measures yours.

## Locutura and the internet

Locutura collects nothing, needs no account and has no server of its own. It goes online only for something that you have
started. These are all it can contact; each learns the internet address of your connection and what is asked for.

| Host | What for | When |
|---|---|---|
| `api.vndb.org` | The Visual Novel Database: who is in a game, whether it is voiced | when you look up a game |
| `store.steampowered.com` | Steam: whether a game has voices | when you look up a game |
| `huggingface.co`, `*.hf.co` | networks and voices, if your copy came without them | when you fetch them |
| `api.nuget.org` | ONNX Runtime, if your copy came without it | when you fetch it |
| an address of yours | a language model that you run or have chosen. **It gets the title of a game, or a small picture of it** | when you look up a game with it, or have a picture described |

With `offline` in the settings it contacts nobody outside your computer; an assistant that runs on it still works. The
interface of the Visual Novel Database is free for uses that are not commercial, so ask them first if you build
something commercial on Locutura.

ONNX Runtime, the library that runs the voices, would report to Microsoft which processor and system you have. Locutura
silences it before it is opened, and does not open it otherwise.

## Removing it

At the end of the page *Settings* there is "Delete everything…". `locutura uninstall` in a terminal does the same: it lists
what it deletes and asks, and closes Locutura. That is about the settings, the profiles of your games, fetched files,
the log, and the key of your assistant in the credential store. Then delete the folder that you unpacked. That is all;
Locutura changes nothing else on your system. By hand, after quitting Locutura with a right click on its icon:

| | |
|---|---|
| Windows | `%LOCALAPPDATA%\locutura`, and "locutura" in the Credential Manager if you had stored a key |
| Linux | `~/.local/share/locutura`, `~/.config/locutura`, and "locutura" in the keyring |

## Documentation

| For using it | For changing it |
|---|---|
| [The command line](docs/cli.md) | [Architecture](docs/architecture.md) and [decisions](docs/decisions/) |
| [Profiles of games](docs/profiles.md) | [Seeing](docs/sight.md), [following](docs/following.md), [speaking](docs/speech.md), [playing](docs/playback.md) |
| [Research](docs/research.md) and [casting](docs/casting.md) | [The reader](docs/reader.md), [the window](docs/window.md), [the made-up game](docs/mock-game.md) |
| [Windows and Linux](docs/platform.md) | [Contributing](CONTRIBUTING.md) |

## Building it

Rust 1.92 or newer. On Linux also the headers of ALSA (Fedora: `alsa-lib-devel`, Ubuntu: `libasound2-dev`).

```bash
cargo run --release -p locutura -- fetch            # what is needed for reading, about 40 MB
cargo run --release -p locutura -- fetch phonon     # the good voices, 78 MB
cargo run --release -p locutura -- play
cargo run --release -p locutura-window              # needs Qt 6.8 or newer, with qmake in the PATH
```

`scripts/package.sh` makes the archives.

## An independent project

Locutura is not affiliated with, endorsed by or sponsored by the makers of any game, by VNDB, Valve, Microsoft, Hugging
Face, Gradium, or anybody else whose work or service it can use. Their names and trademarks belong to them.

Use it for games that you may play. It speaks for you alone and keeps no recordings.

## Licence

[MIT](LICENSE). The voices, networks and libraries have licences of their own, all of them free to use and to pass on:
[packaging/THIRD-PARTY.md](packaging/THIRD-PARTY.md).
