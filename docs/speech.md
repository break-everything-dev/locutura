# Speech

From a clause to sound: `crates/speech`. The numbers are from a two-core test machine without a graphics
card, with one thread.

**Nobody has listened to all of this yet.** "Understood" means below that a speech recogniser wrote down the right
words. Whether a voice is pleasant it cannot say.

```
clause ──► spoken ──► signs or text ──► network ──► trim ──► pieces of sound
           numbers,   Chotu: sounds     streams     no silence,
           noises,    others: text                  equally loud
           stammers
```

## The engines

| | Phonon 31M | Chotu v0.3 | The voices of Windows |
|---|---|---|---|
| For | everybody, unless they choose otherwise | the first start, weak computers | when nothing else works |
| Voices | 42 | 8 | those that are installed |
| To fetch | 67 MB, and 0.26 MB a voice | nothing, it is part of the program (1.2 MB) | nothing |
| Gets | text | sounds | text |
| Languages | English | English | those that are installed |

Others that we measured and left out, by the computing before the first sound of a clause: Piper VCTK (52 ms, but
107 ms for a whole line, and understood worst), Paradee 8M (56 and 164 ms, four voices), Kitten TTS 2 nano (434 ms),
Supertonic 3 (505 ms, and a licence with restrictions on use), Kokoro 82M (1470 ms).

An engine is opened once, `prepare`d for a voice as soon as somebody is cast or their name appears, and then says one
line after another. It hands out each piece as soon as it is there, and stops at the first piece that nobody
wants any more. While nobody speaks, it does nothing.

## What it may cost

What later changes must not make worse, the worst of all runs. `scripts/check-voices.sh` fetches the library and the networks once, runs
the tests that need them, and prints these numbers.

| | Phonon | Chotu |
|---|---|---|
| Computing before the first sound, median (budget) | 24 ms (60) | 7 ms (10) |
| the same, 95 of 100 lines | 32 ms | 9 ms |
| Computing for a second of speech | 0.21 s | 0.02 s |
| Opening it | 0.21 s | 0.17 s |
| Preparing a voice | 66 ms | nothing |
| Memory | 147 MB | 43 MB |
| Words wrong, 30 lines of dialogue (175 words) | 0 and 1 (Easton, Maeve) | 1 (Heart) |
| Words wrong, 40 lines as in visual novels (212 words) | 1 and 2 | 0 |

Times are processor time, not time on the clock: other jobs ran on the same machine. On an idle core the two are the
same. The lines are in `crates/speech/tests/lines`. In the second set, only words that must be heard count, not
noises and names.

## From written to spoken

`spoken` turns a clause into words and pauses, for all engines. Nothing is read letter by letter unless it is meant to
be, as in "FBI".

| Written | Said |
|---|---|
| It's 3:45. · Dr. Weber · $25.50 · Chapter IV · the 2nd key | three forty-five · Doctor · twenty-five dollars and fifty cents · Chapter four · second |
| W-w-what?! | what, what?! (Chotu: the first sound twice, then the word) |
| Nooooo! · Heeey · huuuge | No! · Hey · huge |
| GET OUT OF MY ROOM! | Get out of my room! |
| Kaede-chan | one name, said the Japanese way |
| Hmph. · Tch · Pfft · Kyaa! · Zzz | Humph · Tisk · Puft · Kyah · Zuzz |
| *sigh* · *giggle* · *nods* | Haah · Hehehe · nothing |

**Noises** were chosen by experiment: several spellings of each, said by both engines, with a sentence after them.
The recogniser had to hear something like the noise, no letters, and all of the sentence. The table is in
`noises.rs`; whoever dislikes a noise changes a row there. A recogniser is a poor judge of a sigh, so they should be
listened to first of all.

Known to be weak: Phonon says "Kaede chan" so that "Katie Chan" is heard, and has once swallowed a word
after "Zzz". A word drawn out is said plainly, because all attempts to draw it out sounded like another word. "Read",
"lead" and "wind" are said the same way in every sentence.

## Pronunciation

Chotu needs sounds, and so does Phonon for a word it has been taught. `sounds` asks, in this order:

1. what the player or the profile of the game says (`Engine::learn`),
2. our corrections, `data/words/corrections.txt`,
3. the CMU dictionary, 125,000 words, and words made from them: "unlocked", "Mira's",
4. the rules of Japanese, for words that can be romanised Japanese,
5. a guess, learned from the dictionary: which letters stand for which sounds after which others. On words that it
   had not seen, two out of three were entirely right and 8 % of the sounds were wrong.

Of 183 names and noises that are hard on purpose, from "Persephone" to dialect, 121 are said as dictionaries give them.
19 of those stand in our corrections because of this very test, so expect rather 55 % for names that are new. The
others are said wrongly but as words. `tests/lines/names.tsv` keeps those that are right the way they are.

## The voices

`data/voices/*.json` says of each voice what casting needs to know, see [casting.md](casting.md). Gender, age and
accent of Phonon's voices are what its makers say; for the character voices we derived them from their
descriptions. We measured the rest on the same six sentences:

- **pitch**: the median, and how far it moves in semitones (liveliness),
- **brightness**: how much sound there is between 2 and 7 kHz, compared with that below 1 kHz,
- **pace**: words per minute,
- **loudness**: LUFS. Each voice is brought to -19, so that nobody is much louder than the others,
- **quality**: how much a recogniser misses, and how clean the sound is. Growling creatures are low here.

A model that recognises speakers finds 29 of the 42 voices of Phonon clearly different from all others. There is only one
child, a boy with a low voice; casting uses young women for children.

## What saves time

- **Silence is cut** at both ends. Phonon begins every line with a silent frame of 80 ms and ends it with several. The
  engine stops after two silent frames once the network has said that the line is over: six frames saved a
  line, and none of 150 clauses was cut off.
- **One thread.** With two, neither engine needed less computing, and the game has the other cores.
- **Voices are kept** after Phonon has listened to them, 3 MB each and 48 MB at most.
- **The same line sounds the same** when it is said again: chance comes from the voice and the text. Only Windows
  makes a slightly different sound each time.
- The pace that the player wants is made by [playback](playback.md), not here. Engines get only what belongs to a
  character.

## Credits and conditions

Phonon 31M and its voices by Gradium (Apache-2.0), which builds on Pocket TTS and the Mimi codec by Kyutai; converted
to ONNX by onnx-community. Chotu-TTS v0.3 by KingNish (Apache-2.0), made from synthetic speech of Kokoro-82M by hexgrad
(Apache-2.0). CMU Pronouncing Dictionary, Carnegie Mellon University (BSD). The licences lie beside the files that are part
of the program.

Neither engine says which recordings it goes back to in the end. Gradium asks that listeners know that speech is
synthetic where it matters, and forbids imitating real people.
