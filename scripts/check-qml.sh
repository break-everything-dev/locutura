#!/usr/bin/env bash
# Checks the QML of the window with Qt's own tools, after it has been built. `--fix` puts it in order first.
set -euo pipefail
cd "$(dirname "$0")/.."

mapfile -t files < <(find crates/window -name '*.qml' | sort)
if [[ "${1:-}" == --fix ]]; then
    qmlformat -i "${files[@]}"
fi
for file in "${files[@]}"; do
    # Git may have given the files the line ends of Windows.
    if ! diff -q --strip-trailing-cr <(qmlformat "$file" 2>/dev/null) "$file" >/dev/null; then
        echo "$file is not in order. Run scripts/check-qml.sh --fix." >&2
        exit 1
    fi
done
# The build has left a note where it has put the types of our own module.
modules=$(sed -n 's/^buildDir="\(.*\)"/\1/p' crates/window/.qmlls.ini)
# Builds with and without the pretend reader leave it in the same place, and the tests need the one with it.
if ! grep -q PretendReader "$modules/Locutura/plugin.qmltypes"; then
    touch crates/window/build.rs
    cargo build -p locutura-window --all-features --locked --quiet
fi
qmllint --max-warnings 0 -I "$modules" "${files[@]}"
