# Windows and Linux

`crates/platform` is the only place that knows on which system it runs. It takes pictures of a game's
window, listens for shortcuts, presses "next" and keeps our threads out of the game's way. It does so from
outside: nothing is ever loaded into the game or read from its memory.

## What works where

| | Windows 10 (1903) and newer | Linux with X11, or `XWayland` |
|---|---|---|
| Finding windows | all that people would call one | the same |
| Pictures | [Windows.Graphics.Capture](https://learn.microsoft.com/windows/uwp/audio-video-camera/screen-capture) | the extensions Composite, Damage and MIT-SHM |
| … while other windows cover the game | yes | yes |
| … without the mouse pointer | from Windows 10, version 2004 | yes |
| … without a coloured border around the game | from Windows 11, if the player allows it | yes |
| Shortcuts | `RegisterHotKey` | `XGrabKey` |
| Pressing "next" | `SendInput` | the extension XTEST |
| Giving way to the game | lower priority, and slow cores for work in the background | `nice` |

Windows draws a yellow border around a window of which somebody takes pictures. On Windows 10 no program can
switch it off. On Windows 11 the player decides: under *Privacy & security*, *Screenshot borders*, desktop
apps have to be allowed to turn it off. The border is not in our pictures and does no harm but to the eye.

## What does not work

- **Exclusive full screen.** A few older games take the whole graphics card for themselves, and Windows has
  no picture of them. Choose "borderless" or "window" in the game. Most games that say "full screen" are
  borderless in truth and work.
- **Protected windows.** A program can forbid pictures of its window. Then they are black. Games hardly ever
  do; players for rented films do.
- **Games that run as administrator.** Windows does not pass keys from us to them, so "next" is not pressed.
  Reading them works.
- **Windows of Wayland.** On Wayland programs cannot see each other. Games that run through `XWayland` can
  be read, and that is nearly all of them, with everything that Proton and Wine run among them. Shortcuts
  then work only while a window of `XWayland` has the keyboard, which is when one plays. For the others there is
  a portal that asks the player for each window; it may come later.
- **X servers on another computer.** They cannot share memory with us.

## How a picture is taken

The system keeps a copy of what the window shows, on the graphics card, and tells us when there is a new one.
If there is none, a look ends there. Otherwise only the wanted part is copied into ordinary memory, and the
thread sleeps meanwhile.

- What counts is the picture of the game. Title bar and frame are cut off, whatever the size of the window
  and the scaling of the screen. For the latter each program has to call `set_up_process` first.
- Each area has a memory of its own for whether it has changed, so the text box and the name plate can be
  looked at in turn. There are four such places.
- With two graphics cards, we use the one that the screen is connected to. It is awake in any case, and the
  desktop is put together there, so it already has the picture. The dedicated card is left alone, unless the
  screen is connected to it.
- If a driver is updated or crashes, the camera starts again by itself.
- An open camera costs the graphics card a copy of the window for each picture of the game, at most 40 times
  a second from Windows 11 24H2 on. Drop it when nothing is to be read for a while.

What it costs us, as several runs of `scripts/check-screen.sh` on the runners of GitHub have shown it: 15
looks a second at 1280x250 pixels of a game that fills a screen of 1920x1080. These machines have no graphics
card, so the processor does its work as well. With a real card this has not been measured yet.

| | A look, if the game has drawn | A look, if not | Processor, while the picture moves | …while it does not |
|---|---|---|---|---|
| Windows | 0.7 to 1 ms, in 95 of 100 cases at most 2 ms | 2 to 14 µs | 0.5 to 2.9 % of one core | 0.1 % of one core at most |
| Linux | 0.3 to 0.5 ms, in 95 of 100 cases at most 1 ms | 2 to 13 µs | 0.2 to 0.4 % of one core | 0.1 % of one core at most |

From the moment when the game has drawn a letter until we have it, Windows took 20 ms in the middle of 60 tries
there, and up to 60 ms. Part of that is the desktop, which puts its picture together 60 times a second at best.

## Shortcuts

They are written like `Shift+F1` or `Ctrl+Alt+R`. The keys are F1 to F24, letters, digits, the arrows, Insert,
Delete, Home, End, PageUp, PageDown and Pause. Letters and digits need Ctrl, Alt or Win as well, because
people type with them.

The usual ones all are Shift and a function key. Ctrl, held down, skips text in most visual novels. Alt opens
the menu of many a window. Function keys alone are taken in many games: F5 saves, F9 loads, F11 changes to full
screen. A shortcut belongs to one program at a time; if another one has it, we say so and the others work all
the same. The game does not see the key that we take, only Shift.

## Giving way

`step_back` lowers the priority of the calling thread. There are two kinds:

- **Punctual** is for the thread that looks at the text box. The game comes first when both want to run, but
  Windows is asked not to treat the thread as unimportant, so it still gets a fast core.
- **Background** is for everything that may take as long as it likes. Windows 11 moves such threads to the cores
  that save power. On Linux they get less time than punctual ones when all cores are busy.

## Trying it out

`scripts/check-screen.sh` opens windows of the [made-up game](mock-game.md), compares every pixel, changes their
sizes, covers, hides and closes them, presses the shortcuts, and measures the costs above. CI does this on
Windows and on Linux.
