# 1. Rust, with the window in Qt and in a program of its own

**Status:** accepted

**Context.** A game is running and wants the whole computer. We need an interface to the system for
pictures of windows, a neural network or two, a few milliseconds of delay at each step, and memory
that does not grow. We also need a window with good text, themes and support for assistive technology:
some of the people who want a reader cannot see well.

**Decision.** Everything that runs while the game runs is Rust. The window is made with Qt Quick, bound
to Rust with CXX-Qt, and is a separate program that talks to the reader over a local socket.

**Alternatives.** Python would have let us use every speech engine there is, at the price of hundreds of
megabytes, slow starts and a second language beside whatever does the fast parts. A window drawn by
a Rust toolkit would have been smaller, but their text shaping, fonts for other scripts and
accessibility are behind Qt's. Everything in one program would save 60 MB of memory, but would tie
the voice to the health of the graphics driver, and a machine without Qt could not even build it.

**Consequences.** The reader can be built, tested and used without Qt. There is a protocol to maintain,
and in return the command line can do what the window can. Qt is used under the LGPL: it is linked
dynamically and its libraries lie next to the program, so anybody can replace them.
