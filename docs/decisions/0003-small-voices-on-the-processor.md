# 3. Small voices, on the processor

**Status:** accepted

**Context.** A cast needs many voices that sound different. They have to start within a tenth of a second, beside a
game that wants the graphics card, and everybody may use and pass on what comes with them.

**Decision.** Phonon 31M speaks by default: 42 English voices, the first sound after about 25 ms of computing, a fifth of
one core while it speaks. Chotu, with 1.2 MB and eight voices, is part of the program, so there is always a voice.
The voices of Windows are there for other languages. The pace that the player sets is made behind the voice, on the
way to the loudspeaker, because only there it counts at once.

**Alternatives.** Kokoro sounds as good and needs a second and a half before a clause. Piper has a hundred speakers and was
understood worst. Larger models act better and need the graphics card. Services sound best of all, and would learn every
line that is played.

**Consequences.** English only, for the good voices. Nobody sobs or whispers. eSpeak NG, on which many of these engines
lean for pronunciation, is under the GPL and is not used; we have a dictionary and rules of our own. All measurements
are in [speech.md](../speech.md).
