#!/usr/bin/env bash
# Reads the made-up game with the real library and the real networks. What that needs, about 50 MB, is
# fetched once and kept in the folder `LOCUTURA_SIGHT`, so nothing but the first run needs a network.
set -euo pipefail
cd "$(dirname "$0")/.."

folder="${LOCUTURA_SIGHT:-$HOME/.cache/locutura-sight}"
mkdir -p "$folder"

# `fetch`, and ONNX Runtime.
# shellcheck source=scripts/runtime.sh
source scripts/runtime.sh

files="$(cargo run --quiet --locked --release -p locutura-sight --example models)"
while read -r sum place address; do
    fetch "$sum" "$place" "$address"
done <<<"$files"

export LOCUTURA_ONNXRUNTIME="$folder/$library" LOCUTURA_MODELS="$folder"
cargo test --locked --release -p locutura-onnx -p locutura-sight -- --ignored --nocapture --test-threads 1
