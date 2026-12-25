#!/usr/bin/env bash
# The speech engines with the real library and the real networks. What they need, about 100 MB, is fetched
# once and kept in the folder `LOCUTURA_VOICES`, so nothing but the first run needs a network.
set -euo pipefail
cd "$(dirname "$0")/.."

folder="${LOCUTURA_VOICES:-$HOME/.cache/locutura-voices}"
mkdir -p "$folder"

# `fetch`, and ONNX Runtime.
# shellcheck source=scripts/runtime.sh
source scripts/runtime.sh

files="$(cargo run --quiet --locked --release -p locutura-speech --example files -- phonon 2)"
while read -r sum place address; do
    fetch "$sum" "$place" "$address"
done <<<"$files"

export LOCUTURA_ONNXRUNTIME="$folder/$library" LOCUTURA_MODELS="$folder"
cargo test --locked --release -p locutura-speech -- --ignored --test-threads 1

# What it costs, to compare with `docs/speech.md`.
for voice in "chotu af_heart" "phonon $(sed -n 's|.* voices/\(.*\)\.safetensors .*|\1|p' <<<"$files" | head -1)"; do
    # shellcheck disable=SC2086 # Two words.
    cargo run --quiet --locked --release -p locutura-speech --example say -- $voice "$folder/said" \
        --lines crates/speech/tests/lines/dialogue.txt | sed '/^[0-9]/d'
done
