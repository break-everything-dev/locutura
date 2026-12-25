#!/usr/bin/env bash
# Everything that needs a screen: opens windows of the made-up game, looks at them, presses keys, and
# measures what looking costs. Keep your hands off the keyboard meanwhile.
# On Linux without a screen it brings its own, which needs Xvfb and the window manager openbox.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "$(uname)" == Linux && -z "${DISPLAY:-}" ]]; then
    # `-noreset`: otherwise the screen starts anew whenever the last window on it is closed.
    exec xvfb-run -a -s "-screen 0 1920x1080x24 -noreset" env OWN_SCREEN=1 "$0"
fi
if [[ -n "${OWN_SCREEN:-}" ]]; then
    openbox &
    trap 'kill %1' EXIT
fi

cargo test --locked -p locutura-platform -p locutura-testkit -- --ignored --test-threads 1
cargo bench --locked -p locutura-testkit --bench camera
