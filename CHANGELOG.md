# Changelog

## Unreleased

The first version.

- Research: name a game, and Locutura finds out who is in it, how they sound and whether it has voices already,
  without spoilers. It asks the Visual Novel Database, Steam or your own language model, and only when you ask.
- Every character has a voice that suits them and keeps it, on every engine and on every computer.
- What is known about a game is a file that you can read, change and pass on.
- The text box is found on the screen, and read while it is being typed: every word once, as soon as it is there.
  Nothing has to be set for that. How the letters of a game look is learnt from its first page.
- Sounds, choices and titles that stand outside the box are read as well. Buttons, menus and lists are not.
- It does not matter when you start: also at the title menu, or in a game that changes its letters, its box or its size
  of text in the middle.
- A line is spoken while the game is still typing it, clause by clause, by the character whose turn it is, with or
  without a name plate.
- When you go on, the line stops, finishes its sentence or is said to the end. In auto-play the voice speeds up
  gently when lines are waiting, and Locutura can press "next" for you.
- 42 voices that sound like people, young and old, start to speak within a tenth of a second on an ordinary
  processor, without a graphics card. Eight light ones are part of the program, so there is always a voice.
- Stammering, words drawn out and noises are said and not spelt out: "W-w-what?!", "Nooooo!", "Hmph.", "*sigh*".
- Everything can be done from a terminal: `locutura play` reads the game in front, and `locutura --help` tells the
  rest. The reader itself runs in the background and has no window.
- Files that are needed are fetched when you ask for it, from where and under which licence is said before, and a
  connection that breaks costs nothing.
- The text box is kept once a few lines could be read well there, also for the next session, and a line is never
  said twice because the box, the window or a menu has moved.
- `locutura play` says what is still to be done: files, better voices, the text box, and who is in the game.
- `locutura uninstall` leaves nothing behind.
- If something fails, the reader says so and goes on with the next line. A damaged file is repaired by fetching it again.
- From the last letter of a clause to its first sound it takes a quarter of a second or less, on two cores and without
  a graphics card. `locutura bench` measures it on your computer.
- For weak computers: `locutura settings reading.light true` reads with a smaller network, and the engine Chotu
  needs hardly anything.
- Words on the picture, such as CRASH, and options to choose from are read as well, behind the line and never over it.
- With an assistant of your own, Locutura describes the picture, when you ask or whenever the scene changes.
- A small panel over the game, on Shift+F1: who speaks, what was understood, pace, volume and voice, without
  taking the keyboard away from the game.
- A window for everything else: marking the text box on a picture of the game, the cast and how we know about
  them, voices, settings. In light and dark, with letters of up to twice the size, by keyboard and for screen readers.
