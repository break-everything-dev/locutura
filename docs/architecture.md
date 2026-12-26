# Architecture

Locutura looks at the text box of a game many times a second, understands which words have become
certain since the last look, works out who says them, and speaks them, while the game goes on typing.

## The three rules

1. **The game comes first.** Nothing is computed when nothing has changed on the screen. The graphics
   card is left alone. Our threads have less priority than the game's.
2. **The text box comes first.** Whatever else there is to do, such as looking at the whole picture,
   waits, and never happens in the same pass or on the same thread.
3. **What is said cannot be taken back.** A word is spoken once it is certain, not once it is likely.

## Crates

```
    window              cli                     programs
       │                │ │
       ▼                ▼ ▼
   protocol ◄──────────── reader                the service
       │                    │
       │       ┌────────┬───┴──┬─────────┬─────────┐
       ▼       ▼        ▼      ▼         ▼         ▼
   platform  casting  sight  speech    audio    testkit
       │       │        │ │    │ │                 │
       │       │        │ └────┼─┴───► onnx        │
       ▼       ▼        ▼      ▼                   ▼
   ──────────────────── core ─────────────────────────
```

Left out of the picture: the programs and the reader use `core` themselves, the window and the reader also use
`platform`, and the reader `onnx`. `audio` stands alone.

| Crate | What it knows | What it must not know |
|---|---|---|
| `core` | text that grows, who speaks, when a clause is certain, how fast to speak; the profile of a game, the settings | the time, files, the screen, sound: it is told everything |
| `sight` | pixels: what has changed, where the lines are, what they say, where the text box is | windows, the meaning of the text |
| `speech` | how words are pronounced; engines that turn them into sound | who speaks, loudspeakers |
| `onnx` | ONNX Runtime: opened once in a process, with settings that leave the processor to the game | what the networks are for |
| `audio` | loudspeakers, the pace that can be changed at once, fading out | text |
| `platform` | Windows and Linux: pictures of windows, shortcuts, pressing "next", priorities | everything above |
| `casting` | profiles on disk, research on the internet, which voice suits whom | the game that is running |
| `protocol` | what reader, window and command line say to each other | how any of it is done |
| `reader` | puts these together: threads, the service, downloads | drawing |
| `cli` | the program `locutura` ([cli.md](cli.md)) | anything but the protocol, how to run the reader and what it leaves on the disk |
| `window` | the program `locutura-window`: the panel over the game, the settings. Needs Qt | anything but the protocol |
| `testkit` | a made-up game for tests and for trying things out | |

Arrows are dependencies in `Cargo.toml`; Cargo sees to it that nobody takes a shortcut.

## From a pixel to a sound

```
 eyes                  desk                    voice                sound card
┌───────────────────┐ ┌─────────────────────┐ ┌──────────────┐     ┌──────────────┐
│ a new frame?      │►│ which words are     │►│ pronounce    │────►│ pace, volume,│
│ copy the box      │ │ certain, who says   │ │ synthesise   │     │ fade, play   │
│ ink that is new?  │ │ them, are they      │ └──────────────┘     └──────────────┘
│ read those lines  │ │ still worth saying? │
└───────────────────┘ └─────────────────────┘
 scene: the whole picture, only while the text box is at rest
```

Each of these is a thread. [reader.md](reader.md) tells what wakes whom.

Between threads there is always the *newest* picture, never a queue of old ones: a reader that has
fallen behind has to skip looks, not to catch up with them. Texts to be spoken do queue, and
`core` decides which of them are still worth saying.

## Two programs

The reader has no window and the window does no work. If the window is closed, or crashes together
with the driver of the graphics card, the reading goes on. The command line is a client like the
window, so one can do what the other can.

## Decisions

The reasons behind the larger choices are in [decisions](decisions/).
