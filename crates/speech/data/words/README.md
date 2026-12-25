# Words and how they are said

| File | What it is |
|---|---|
| `english.gz` | The [CMU Pronouncing Dictionary](https://github.com/cmusphinx/cmudict), 125,000 words, each divided into groups of letters with the sounds they stand for |
| `LICENSE-CMUdict.txt` | Its licence, a BSD licence of two clauses |
| `common.txt` | 7,215 words that everybody knows: those of which ordinary books are full, counted in twenty novels in the public domain, and some that the novels are too old for |
| `corrections.txt` | What we say otherwise than the dictionary. Add a line if it has a word wrong |

`english.gz` is, unpacked: the length of a header (four bytes, the smallest first), the header as JSON, then two bytes for
each group of letters in alphabetical order of the words, with a zero after each word. The header has `groups`, the letters
and sounds that the numbers from 1 on stand for, and `odd`, the words whose letters say nothing about their sounds.
The division into groups was made for another project of ours, with a program that aligns letters and sounds.
