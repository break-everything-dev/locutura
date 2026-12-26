#!/usr/bin/env bash
# Whether everything that should be on the screen can be seen there: the window, the panel over a game in full
# screen, and who has the keyboard. Opens windows, closes them and presses keys, so leave the computer alone
# meanwhile. Plays no sound.
# Usage: scripts/check-desktop.sh [FOLDER]    with a folder, it puts pictures of the screen there
# On Linux without a screen it brings its own, which needs Xvfb and the window manager openbox.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "$(uname)" == Linux && -z "${DISPLAY:-}" ]]; then
    exec xvfb-run -a -s "-screen 0 1920x1080x24 -noreset" env OWN_SCREEN=1 "$0" "$@"
fi
if [[ -n "${OWN_SCREEN:-}" ]]; then
    openbox &
    trap 'kill %1' EXIT
fi
if [[ -n "${1:-}" ]]; then
    mkdir -p "$1"
    LOCUTURA_PICTURES=$(cd "$1" && { pwd -W 2>/dev/null || pwd; })
    export LOCUTURA_PICTURES
fi

cargo build --locked -p locutura -p locutura-testkit --bin locutura --bin mock-game
cargo test --locked -p locutura-window --all-features --test desktop -- --ignored --nocapture
