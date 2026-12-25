#!/usr/bin/env bash
# Everything that has to pass before a commit. CI runs the same.
# Usage: scripts/check.sh [window]
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check
if [[ "${1:-}" == window ]]; then
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked --quiet
else
    cargo clippy --all-targets --locked -- -D warnings
    cargo test --locked --quiet
fi
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked --quiet
if command -v cargo-deny >/dev/null; then cargo deny --log-level error check; fi
echo "All good."
