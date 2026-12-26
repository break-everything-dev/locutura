# 2. Ask the pixels first, and read every word once

**Status:** accepted

**Context.** Text appears letter by letter. The obvious way, recognising the box again and again, costs about 60 ms of
one core for each look and mostly returns half words, with full confidence. A game is running beside us.

**Decision.** Plain arithmetic on the pixels finds the ink, its lines and gaps, and whether it still grows. The network
sees a word when the ink says that it is complete, and never again. The detector, which is usually the first step of
text recognition, only learns and checks: it looks at pages that have come to rest.

**Alternatives.** The recogniser that is part of Windows is meant for programs from the store, needs language packs and
tells nothing about its certainty. Reading memory or loading code into the game ("text hooking") is exact where it
works, but it works for few games, looks like an attack to others, and breaks with every update.

**Consequences.** Reading takes 4 to 9 % of one core while a game types. The style of the letters has to be learnt for
each game, and where that goes wrong, a whole scene is read badly. Text on a bare moving picture stays the weak
spot. The numbers are in [sight.md](../sight.md).
