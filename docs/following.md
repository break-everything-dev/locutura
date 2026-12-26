# Following a text that is still being typed

How `crates/core` turns looks at a text box into speech, by which rules, and where it errs. The numbers
are from `cargo run --release -p locutura-core --example measure` on a two-core machine: four scripts of
our own with 415 words, typed by a simulated game a hundred times and seen by simulated eyes.

## When a word is certain

What has been said cannot be taken back. So a word is handed out when it is **whole**, because something
follows it or the line has ended, and when it was **read reliably**: twice the same, or once with a
confidence of 0.95. If looks cannot agree, the third settles it by majority, weighted by confidence.
Nothing is certain at the first look at a passage: it may have missed a line, and nobody would know. A
picture that is still counts like a second look.

Nothing follows the last word on the screen. It counts as whole if it was read reliably and ends with a
comma or the like. A full stop also has to stand for as long as this game takes for a letter; otherwise
"Wait..." would be said as "Wait."

A pointer that blinks behind the text (`▼`, `»`, or a "v" or "." that a recogniser makes of it) is no
word. A single letter behind the end of a sentence is ignored until a second one follows.

## Where a text is cut

| After | Cut |
|---|---|
| `.` `!` `?`, and dots before a capital letter | always |
| `,` `;` `:` `—`, and other dots | from 12 letters on for the first clause, 25 for the others |
| a word before "and", "because", "which"… | from 40 letters on for the first clause, 60 for the others |
| a line that stands alone: a name, a heading, an option | always |
| anything | when the text is complete |

The first clause may be short, because it is the one the player waits for. It lasts about 0.8 seconds,
and in that time a game types the next one.

Full stops in "Dr. Ade", "3.5", "e.g.", "No. 5" and "J. Okoro" end nothing. If only the next word can tell,
it is waited for. If the game pauses for 250 ms after a comma or a full stop, the clause is handed out
however short it is. The text is complete 700 ms after the last letter, or after 300 ms if all of it was
there at once.

Words divided at the end of a line are joined: "under-" and "standing" become "understanding". The hyphen
stays if the first half is one of about 60 that often begin a compound ("well-", "self-", "twenty-"), if the word
has another hyphen, if a capital letter follows, or in a stutter. So "sea-" and "green" become "seagreen",
which sounds nearly the same.

## The same passage or the next one

If the look says that a new page begins (`fresh_page`), that is believed. Otherwise the words decide. What
does not fit speaks for a new passage, unless it is usual: more text at the end, a line missing as a whole,
lines that have scrolled away at the top, a word that only one look had read. If more than one word in
four speaks against the passage, the look shows something else. A second look has to confirm that, except
after the box was empty or if the name plate has changed as well.

A line that begins like the last one is recognised because a text only ever gets longer. A box may be
empty for 350 ms without the passage being over.

**A line that comes back** after a menu, a hidden box, another place or another size of the window is a new passage,
but nobody wants to hear it twice (`echoes.rs`). If the last text was heard to its end, and the box was empty for half
a second since then or has been moved, whatever begins like it is held back until it says something else, a letter in
twelve forgiven. In a game that types, a text that is there at once is taken for a menu and does not count as a line
between the two. Two people who say "No." one after the other are still heard twice.

In games that add page to page only the new page is said, and `Finished` is told after each. If the name
plate changes with it, the new page is a passage of its own.

## How well it works

| Eyes | Words | Lost | Said twice | Misread |
|---|---|---|---|---|
| know the ink, as `Look` describes it, and read without mistakes | 498,000 | 0 | 0 | 0 |
| know only words; misread 3 in 100 at every look, lose 1 line in 200, look irregularly | 498,000 | 19 | 98 | 281 |

at 20, 40 and 90 letters a second and with the text there at once; 10, 20 and 30 looks a second; with and
without fading, pauses at commas, and markers.

How long a clause has been complete on the screen when it is handed out, for eyes that know the ink and look
20 times a second:

| The game types | Half of the clauses | 9 of 10 | 99 of 100 |
|---|---|---|---|
| 20 letters a second, with pauses | 177 ms | 328 ms | 792 ms |
| 40, fading in | 143 ms | 203 ms | 762 ms |
| 90 | 128 ms | 166 ms | 762 ms |
| at once | 133 ms | 169 ms | 762 ms |

Most of this is one wait: the last word of a text can only be read when no letter has come for 120 ms. Eyes
that read half-typed words hand out half of the clauses after 50 to 160 ms. The slowest are texts that end
without a full stop, for which only time can tell that nothing more comes.

The voice need not wait for the line. In lines that take longer than 1.5 seconds to type, the first clause
is there after 1.6 instead of 3.4 seconds at 20 letters a second, and after 0.7 instead of 2.2 at 40.

A look costs 1.2 µs in an ordinary line and 9 µs with 300 words on the screen; one in a hundred costs 8 and
32 µs. A picture that has not changed need not be looked at again: `Follower::due` says when time alone will
tell something.

## Who speaks

A **name plate** is matched with the cast: first by the same letters, then without titles and honorifics
("Dr.", "-san"), then as a part of a full name if it fits only one, then with one misread letter in names of
four letters or more, and two from eight letters on. Letters that look the same (I, l, 1; O, 0; rn, m) are no
mistakes. Remarks such as "(whispering)" are left out. Of "Ada & Ben" the first who is known speaks.
Anybody else joins the cast, if it can be a name: whole sentences are told as text, and numbers are ignored. Somebody
whose name stands on a known plate is somebody at once. A name in any other place, or an unusual one such as "Voice
from the radio", has to be seen in two texts. Until then its owner has a voice but is not in the profile, because
menus and pages show many things where names are expected. "???" is always the same unknown person, even if the profile lists it as an
alias of somebody: the voice would give the secret away.

**Without a plate** the name may be in the text: `Ada: …`, `[Ada] …`, `Ada「…」`, `Ada "…"`, or on a line
above. A name of the cast is believed at once. An unknown one is read out like any text until the game has
shown that this is its habit: the same name twice, three passages that begin like this, or one name of the
cast. "Note:", "Chapter" and their like are never names.

**Quotation marks** separate what is said from what is told. Behind a name they only do so if the line begins
with one and if this game puts speech in quotation marks at all. A quotation without a name is said by
whoever tells the story, like in a book that one person reads aloud. Text in brackets is a thought, and
`*sighs*` is told.

**The form** of the text is made fit for a voice, never its words: decorations go, `......` becomes `…`,
`!!!???` becomes `?!`, and `NOT NOW!` becomes `Not now!`, while `FBI` and `TV` stay.

## What is still worth saying

When the player goes on, the line is cut, its sentence is finished, or everything is said, as the settings
want. In the last case speech can be late. For each second that is late the pace rises by a fifth, up to the
limit, but by no more than 0.3 in a second, and it falls by 0.1 in a second. If more than 10 seconds are late
even at the highest pace, whole passages are left out, the oldest first, until 4 seconds are left, and that is
reported.

In auto-play a page stays for some time, and longer the longer it is. This is what a voice needs that says 15
letters a second at the pace 1:

| Letters a second | A page stays for | Highest pace | Longest wait | Left out with the limit 1.6 |
|---|---|---|---|---|
| 30 | 1.5 s + 40 ms a letter | 1.07 | 0.3 s | none |
| 60 | 1.5 s + 40 ms | 1.17 | 0.9 s | none |
| 120 | 1.5 s + 40 ms | 1.41 | 2.8 s | none |
| 60 | 1.0 s + 30 ms | 1.58 | 3.4 s | none |
| 120 | 1.0 s + 30 ms | 1.93 | 4.7 s | none, but the wait is 5.7 s |
| 60 | 0.5 s + 20 ms | 2.10 | 4.6 s | none, but the wait is 8.5 s |
| 120 | 0.5 s + 20 ms | 2.43 | 4.6 s | 3 of 40 pages |

So 1.6 is enough for every game that leaves its lines for a second and 30 ms a letter.

"Next" is pressed for the player when the text is complete and has been said and the pause has passed: once for
each text, never where there is something to choose, and never where something was not read aloud because the
settings say so.

## Known limits

- For eyes that do not know the ink: the same line twice in a row is said once if nobody looked while the second
  was incomplete, and a line that is lost in two looks one after the other can be said twice.
- Text that comes back after a menu had covered it is said again.
- If the name plate appears later than the first clause, that clause has the wrong voice.
- A marker that stands directly behind a last word without a full stop, and is read as a letter, is said with it.
- Abbreviations, first halves of compounds, titles, and words that are no names are lists for English. Of
  Japanese and Chinese, sentences and commas are understood, and nothing else.
- "said Ada" after a quotation is not used to find the speaker: it comes when the words have already been said.
- Italics cannot be seen here, so thoughts in italics are told like anything else.
