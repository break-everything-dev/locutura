# Research

When you name a game, Locutura can find out who is in it, how they sound, and whether the game has voices
already. It asks only when you ask, and it asks only the hosts below. With `offline` in the settings it asks nobody
outside your computer: only an assistant that runs on it, at an address such as `http://localhost:11434`, still works.

## Who is asked

| Who | Host | What for | What they learn |
|---|---|---|---|
| [The Visual Novel Database](https://vndb.org) | `api.vndb.org` | who is in a visual novel, how they are, whether it is voiced | the title you search for and the game you choose |
| Steam | `store.steampowered.com` | which games have a title like yours, in every search, and whether one of them has voices | the same |
| Your assistant, if you have one | the address in your settings | who is in a game that nobody else knows; what can be seen in a scene | the title; a picture of the game each time a scene is described |

Pictures go to the assistant when you ask for a description, or after every new scene if `scene.describe` is
`on_change`. If its address begins with `http://` and is not in your own network, others on the way can see them.
`locutura hosts` shows this table as it is with your settings.

The first two are the table `HOSTS` in `crates/casting/src/research/hosts.rs`; no question can be made for any
other host. Each request carries the name and version of Locutura and the address of its repository, and
nothing about you. Redirections are not followed.

A search costs two requests. Looking up a visual novel costs three, and one more for every further hundred
characters: about 5 KB for each character. The interface of the database is free for uses that are not
commercial and allows 200 requests in five minutes. If a host says that it has too much to do, Locutura
waits as long as it is told, up to three times and never longer than a minute, and then gives up.

What comes from the database keeps its licence, the Open Database License. That is of no concern while a
profile is on your computer. If you publish profiles, leave the entry in `sources` where it is.

## No spoilers

A voice must not give the story away. Therefore

- characters whose very presence is a secret are left out. If they turn up, they get a voice then;
- of gender only the apparent one is taken. The database keeps the true one next to it, marked as a spoiler;
- traits and tags that are marked as spoilers or as lies are left out;
- aliases are taken only if they look like the name: "Minorin" for "Minori". The database does not mark
  aliases as spoilers, and many of them are who somebody really is;
- descriptions are not even requested.

Of thousands of traits only those in `vndb/traits.rs` are looked at: about age, temper and speaking. Of the
tags only those in `vndb/setting.rs`: genre, place and time. Nothing sexual is on either list.

## Has it voices?

That is a question for each edition, not for each game. Locutura takes the newest official and complete
edition in English for a computer, or what comes closest to that, and says how the others differ: *Fully
voiced in the 2015 edition. No voices in the 2009 edition.* The database does not say in which language
an edition is spoken; if the game was not written in English, the sentence says so.

On Steam an asterisk marks the languages with "full audio support". Publishers set it themselves, and some mean
music and noises.

## The assistant

There is one question, and it is the same for a model on your computer (Ollama), for a server that speaks
the language of OpenAI's interface, and for a chat on some website into which you paste it by hand. The
answer may have any amount of talk around it. What a model says is always marked as `inferred`, with the
name of the model and how sure it says it is. Below 30 % nothing is taken, and of the words about somebody's
manner only those that say something about a voice.

A key is taken from the variable `LOCUTURA_ASSISTANT_KEY`, or else from the credential store of the system. It
is never written to a file or a log. It is not sent without encryption, unless the server is in your own
network.

## Which knowledge beats which

1. `player`: what you have said. Nothing changes it.
2. `documented`: what a source says in as many words.
3. `inferred`: what a model says, or what follows from something else, such as a name.
4. `default`: nobody knows.

Better replaces worse. Between equals **the older stays**: asking again fills gaps and never makes a game sound
different. Nobody is removed, and voices that have been given stay, even if it turns out that they were given
for a wrong reason: whoever has listened to a voice for ten hours does not want another one. To have somebody
cast again, take their voice away.

For the age there are several witnesses in one source. How old somebody *looks* comes first, because a vampire of
300 years with the face of a student should sound like a student. Then the number of years, then what follows
from a role, such as a pupil or a grandmother.

## The same person?

People are compared by all their names. Order, accents, titles (*Mr*, *Dr*), honorifics (*-san*, *-chan*) and
the spelling of long vowels (*Yuuto*, *Yūto*, *Yuto*) make no difference. If one name is a part of the other,
"Mira" and "Mira Vale", it is the same person only if nobody else could be meant. A man and a woman are not the same
person unless they share the whole name.
