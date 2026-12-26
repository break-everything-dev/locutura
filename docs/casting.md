# Casting

From what is known about somebody to the voice that suits them.

```
Character ──► Wish ──► the voice that misses it least ──► VoiceChoice
gender, age,  pitch, liveliness,   and that nobody        engine, voice,
manner        pace, brightness     near them has          shift, pace
```

## What a voice should be like

`Wish::of` turns words into numbers and keeps the reasons: *Lower and darker for ‘gruff’: VNDB lists ‘Masculine
Speech’.* The words are a table in `crates/casting/src/voices/clues.rs`. Disagree with a decision? Change a row
there.

- The strongest word counts in full, the next one half, the third one a third. *Low*, *gruff* and *grumpy*
  describe one voice, not three steps downstairs.
- "Not at all shy" is not shy.
- Age adds its share: children are livelier and brighter, old people slower and darker.
- If nothing is known but gender and age, the id decides on up to a semitone and a half. Otherwise three
  nameless students would be triplets.

## Finding it

Every voice of the engine is compared with the wish, and the smallest sum of penalties wins. A penalty of 1
is a difference that one notices when both voices are played one after the other. The numbers are at the top
of `fit.rs`.

| | Penalty |
|---|---|
| the wrong gender | 30: worse than all others together |
| a wrong region, if an accent is known | 4.5 |
| age | 1.5 for each step |
| pitch | 0.4 for each semitone, for children 0.6, and 0.65 if a word such as *deep* asks for it |
| liveliness | up to 4 |
| brightness | up to 2.4 |
| poor quality | up to 5 for those who hardly appear, 14 for the protagonist, 24 for the narrator |
| having the voice of somebody else | 5 to 20, the more, the more one of the two matters |
| sounding similar to somebody else | up to 3, likewise |

Liveliness and brightness are compared by rank among the voices of the same gender, because every engine
measures in its own way. The pitch that a wish asks for is counted from the middle of the engine's own voices.

What the best voice still lacks in pitch is half made up for with `shift`: at most 1.5 semitones, for children 3.
A voice that is moved further sounds like a machine.

## Who comes first

The narrator, then the cast by `weight`, then by id. Whoever has a voice keeps it, so a new character never
changes the voices of the others.

- **The narrator** is calm and clear, because this voice is heard most, and everybody else keeps away from it.
- **Children** are played by bright women's voices, moved up a little, as in animated films. That goes for
  boys as well.
- **If there are more people than good voices**, those who hardly appear share, and differ in pitch. Two people who
  talk to each other should never share a voice, but nobody knows who talks to whom. `weight` is all there is
  to go by: whoever matters is taken to meet everybody.
- **Voices that people take for each other** do not meet in one game. The table of an engine lists them (`alike`),
  measured with a network that tells speakers apart and checked by ear. It counts nearly as much as the same voice.
- **The same profile and the same engine give the same voices**, on every computer. No random numbers, no
  dependence on the order of the voices, and the logarithms are our own.

## Somebody new

If a name appears that nobody knows, its owner needs a voice at once. Gender and age are guessed as far as
that is safe:

1. from words: *Old Man*, *Girl A*, *Mira's Mother*, *Mr.* The game says that itself, so it counts as documented. So
   does what others have called them before: "I was told to ask for a Mr. Harrow";
2. from the given name, if it is on one of the lists in `names/given.rs`. We have put them together by hand, and what they do not know
   is looked up in two longer ones that are in the public domain (`data/first-names`). They
   leave out names that women and men share, or mark them as such;
3. from the ending: Japanese names in *-ko* are nearly always women's, those in *-hiko* and *-suke* men's.

With everybody else women's and men's voices take turns, and each gets the one that stands apart most from those
already heard. **"???"** gets a voice between a
man's and a woman's, quiet and even, that does not give away who is behind it. There is one for all of them.

## Several engines

Everybody has one voice on each engine. Another engine casts everybody anew, but the voices on the first one
stay, and are there again when you go back. A voice you have chosen counts for the engine it belongs to.
