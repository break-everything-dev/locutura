# Contributing

```bash
scripts/check.sh            # everything that has to pass, except the window
scripts/check.sh window     # the window; needs Qt 6.8 or newer and `qmake` in the PATH
scripts/check-desktop.sh    # looks whether the window, the panel and the marking can be seen on a desktop
scripts/check-screen.sh     # opens windows, presses keys and measures; for changes in `platform`
scripts/check-voices.sh     # speaks with the real engines, after fetching them; for changes in `speech`
scripts/check-sight.sh      # reads the made-up game with the real networks, after fetching them; for changes in `sight`
```

Read [docs/architecture.md](docs/architecture.md) first. It says which crate may know what, and Cargo
enforces it. If you need a new arrow between two crates, the design needs a conversation.

## House rules

- **The game comes first.** Whatever runs while nothing changes on the screen is a bug. Measure with
  `locutura bench` before and after, and say the numbers in the commit.
- **The core is told, it does not ask.** No clock, no file and no thread in `crates/core`.
- **Say where it came from.** What is known about a character carries its `Basis` and a reason.
- **What the player has decided, no program changes.**
- **Errors are for people**: what happened, and what to do. Nothing is swallowed silently.
- **Whatever the window can do, the command line can do**, and the other way round.
- **Tests describe behaviour**, in names that read as sentences. A test that needs a network, a model or
  a screen is marked `#[ignore = "needs …"]`.
- **Comments explain why.** The code should already say what. Public items have documentation.
- `unsafe` is forbidden outside `platform` and `window`, and has a `SAFETY` comment there.
- British spelling, in code and prose.
- Commit messages: imperative subject under 72 characters, body for the why. `main` is only ever
  added to.
- What users notice goes into `CHANGELOG.md`, under *Unreleased*.
- **Whatever is fetched is pinned**: models by revision and SHA-256, actions of CI by commit, crates by
  `Cargo.lock`.
- No personal data, host names, local paths or keys in code, tests, docs or commits. No pictures,
  names or texts from real games: the test scenes are our own.
- Dependencies are under permissive licences; `cargo deny check` keeps watch. The one exception is Qt
  (LGPL), which is linked dynamically.
