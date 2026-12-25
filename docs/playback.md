# Playback

How sound gets from the voice to the loudspeaker (`crates/audio`), and why the pace can be changed in
the middle of a word.

## Two ways to be faster

A voice can be asked to speak faster when it makes a line. That sounds best, but it is too late for a line
that has already been made, and the player who turns the knob wants to hear it now. So there is a second
one behind it: `Stretch` cuts the finished sound into blocks of 12 ms and puts them closer together or
further apart. Each block may move by up to 8 ms, to where its waves continue those before it, which keeps
the pitch as it is (the method is known as WSOLA). At a pace of 1 every sample comes out as it went in.

`reader` uses the first for what is constant, such as a character who speaks slowly, and the second for
everything that changes: the player's pace, and catching up.

## Higher and lower

Somebody who is cast with a voice that is a little too low or too high can have it moved by a few semitones
(`Feed::begin`). The sound is played faster or slower, which moves the pitch and makes the speaker sound
smaller or larger, and then `Stretch` gives it its length back.

## What counts at once

Everything in `Controls` counts from the next piece that the sound card asks for, about a hundredth of a
second later: pace, volume, pause.

`Feed::cut` takes a single piece out, wherever it is. If it is being heard, it fades out within 35 ms and what
waits behind it begins. If it is waiting, it is left out when its turn comes. If the voice is still making it,
the voice is told to stop (`Piece::push` breaks), and if it has not been begun, it is refused at the door.

## Rules of the callback

The sound card calls `Mixer::fill` a hundred times a second on a thread that must never be late. There:
no waiting, no lock, no allocation, no logging. The two sides share three rings (samples, marks that say
where a piece begins and ends, and places that have been cut) and a few atomic numbers. The lock in `Feed` is only between the voice and
whoever cuts it off.

If the voice does not keep up, the last block fades out and the next one fades in. There is a gap, but no
click.

## Trying it

`cargo run --release -p locutura-audio --example pace -- IN.raw OUT.raw 24000 1.4` changes the pace of raw
32-bit samples and says how much time that took.
