# First names

`women.txt` and `men.txt` are made from the lists of English first names in "Moby Words II" by Grady Ward, which are in
the public domain, as published in the packages `@stdlib/datasets-female-first-names-en` and
`@stdlib/datasets-male-first-names-en`, version 0.2.3 (data under PDDL 1.0 and CC0 1.0).

Left out: names that stand in both lists, names shorter than three letters or with other signs than letters, words
that ordinary books are full of (`crates/speech/data/words/common.txt`), and everything that
`src/names/given.rs` already knows.
