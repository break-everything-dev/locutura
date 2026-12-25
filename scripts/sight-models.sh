#!/usr/bin/env bash
# Fetches what the tests of the reader need: the networks and, on Linux, the library that runs them.
# Usage: scripts/sight-models.sh FOLDER
# Then: export LOCUTURA_MODELS=FOLDER LOCUTURA_ONNXRUNTIME=FOLDER/libonnxruntime.so
#       cargo test --release -p locutura-sight -- --ignored
set -euo pipefail
cd "$(dirname "$0")/.."
folder=${1:?Name a folder.}
mkdir -p "$folder"

is_there() { echo "$2  $1" | sha256sum --check --quiet 2>/dev/null; }

cargo run --quiet --locked -p locutura-sight --example models | while read -r name sha256 address; do
    file=$folder/$name
    is_there "$file" "$sha256" && continue
    curl --fail --silent --show-error --location --retry 3 --output "$file" "$address"
    is_there "$file" "$sha256" || { echo "$address is not the file that it should be." >&2; exit 1; }
done

[[ $(uname) == Linux ]] || exit 0
library=$folder/libonnxruntime.so
sha256=6c1585d1bbf45b0712ea4a21b705c5fcb4ba04ff2e30f1fbf81a49faf658638f
if ! is_there "$library" "$sha256"; then
    unpacked=$(mktemp -d)
    trap 'rm -r "$unpacked"' EXIT
    python3 -m pip install --quiet --no-deps --only-binary=:all: --python-version 3.13 \
        --platform manylinux_2_28_x86_64 --target "$unpacked" onnxruntime==1.32.0
    cp "$unpacked/onnxruntime/capi/libonnxruntime.so.1.32.0" "$library"
    is_there "$library" "$sha256" || { echo "This is another ONNX Runtime than expected." >&2; exit 1; }
fi
