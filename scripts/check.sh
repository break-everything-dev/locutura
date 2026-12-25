#!/usr/bin/env bash
# Everything that has to pass before a commit. CI runs the same.
# Usage: scripts/check.sh           everything except the window
#        scripts/check.sh window    the window, which needs Qt
set -euo pipefail
cd "$(dirname "$0")/.."

# Without a name, cargo takes the crates in `default-members`.
crates=()
if [[ "${1:-}" == window ]]; then
    crates=(-p locutura-window --all-features)
    # The window is tested without a screen.
    export QT_QPA_PLATFORM=offscreen
    # On Windows Qt would tell the results to a debugger only.
    export QT_FORCE_STDERR_LOGGING=1
fi

cargo fmt --all --check
cargo clippy "${crates[@]}" --all-targets --locked -- -D warnings
cargo test "${crates[@]}" --locked --quiet
# Every version of Qt formats a little differently, so the QML is only checked with the one on Linux.
if [[ "${1:-}" == window && "${OSTYPE:-}" == linux* ]]; then scripts/check-qml.sh; fi
RUSTDOCFLAGS="-D warnings" cargo doc "${crates[@]}" --no-deps --document-private-items --locked --quiet
if command -v cargo-deny >/dev/null; then cargo deny --log-level error check; fi
echo "All good."
