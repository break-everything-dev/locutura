#!/usr/bin/env bash
# The whole of Locutura as players have it: fetches its files once (120 MB, kept in the folder that is named),
# measures it, and has it read the made-up game from its window. Plays no sound.
# Usage: scripts/check-whole.sh [FOLDER]
# On Linux without a screen it brings its own, which needs Xvfb and the window manager openbox.
set -euo pipefail
cd "$(dirname "$0")/.."
export LOCUTURA_HOME=${1:-$HOME/.cache/locutura-whole}

if [[ "$(uname)" == Linux && -z "${DISPLAY:-}" ]]; then
    exec xvfb-run -a -s "-screen 0 1920x1080x24 -noreset" env OWN_SCREEN=1 "$0" "$LOCUTURA_HOME"
fi
if [[ -n "${OWN_SCREEN:-}" ]]; then
    openbox &
    trap 'kill %1' EXIT
fi

cargo build --release --locked -p locutura -p locutura-testkit --bin locutura --bin mock-game
locutura=target/release/locutura
"$locutura" fetch onnxruntime reading phonon
"$locutura" quit

"$locutura" bench
"$locutura" bench --engine chotu --light
cargo test --release --locked -p locutura --test on_screen -- --ignored --nocapture
