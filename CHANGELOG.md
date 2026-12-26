# Changelog

## Unreleased

- A page on which there is nothing but "...", "!?" or a dash no longer stops hands-free play: nobody says it, the panel
  shows it, and "next" is pressed after the usual pause. "!" and "?" alone are no longer read as "1" and "7".

## 0.1.0

The first version. Unpack it, start `locutura-window`, choose your game.

**Reading**

- Lines are spoken while the game is still typing them, clause by clause, by the character whose turn it is. From the
  last letter of a clause to its first sound it takes about a quarter of a second.
- The text box is found by itself, and you can correct it on a picture of the game. How the letters of a game look is
  learnt from its first page.
- Sounds, places, chapter titles and choices that stand outside the box are read as well. The buttons and menus of the
  game are not.
- When you go on, the line stops, finishes its sentence or is said to the end, as you like. In auto-play the voice
  speeds up gently when lines are waiting. Locutura can press "next" for you, and waits at choices.

**Voices**

- 42 voices, young and old, men and women, a boy and a few creatures, and eight light ones for weak computers. All of
  them run on the processor and need no graphics card.
- Every character gets a voice that suits them and keeps it. Name the game, and Locutura looks up who is in it, without
  spoilers, and whether it has voices already.
- The pace changes at once, from half to three times as fast.
- "W-w-what?!", "Nooooo!", "Hmph." and "*sigh*" are said, not spelt out.

**The rest**

- A panel over the game on Shift+F1 that leaves the keyboard to the game; a window for the cast, the voices and the settings, in
  light and dark, by keyboard and for screen readers; and a command line that can do the same.
- Everything is in the download. Nothing is fetched and nobody is contacted unless you ask for it.
- With a language model of your own, Locutura describes the picture.

**Known limits**

- It has been tried with a made-up game on Windows and Linux and with games made in Ren'Py on Linux. Other engines, real
  graphics cards and Windows 10 are still to be seen. If something is read badly, please tell us which game it was.
- The good voices speak English only.
- Pages that fill the screen with text are read by the narrator alone, and the first of them with gaps.
- Windows draws a thin yellow line around the game while it is being read. Windows 11 can be told not to:
  *Privacy & security*, *Screenshot borders*.
