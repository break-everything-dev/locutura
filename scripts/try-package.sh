#!/usr/bin/env bash
# Unpacks the archive in dist/ somewhere else and sees whether it works there without the internet and
# without anything that only the machine that built it has.
set -euo pipefail
cd "$(dirname "$0")/.."
sources=$PWD

place=$(mktemp -d)
# What the reader has written down says why something went wrong. On Windows, a program that is just ending
# still holds its folder.
trap 'code=$?; [[ $code == 0 ]] || cat "$place"/home/*.log; cd /; sleep 2; rm -rf "$place" || true; exit $code' EXIT
shopt -s nullglob
archives=("$sources"/dist/*.zip "$sources"/dist/*.tar.gz)
archive=${archives[0]:?There is no archive in dist/. Run scripts/package.sh first.}
echo "$(basename "$archive"): $(($(stat -c %s "$archive") / 1000000)) MB"
if [[ $archive == *.zip ]]; then 7z x -bso0 -o"$place" "$archive"; else tar xzf "$archive" -C "$place"; fi
cd "$place"/locutura-*

# Qt from the PATH would hide that one of its libraries is missing.
PATH=$(echo "$PATH" | tr ':' '\n' | grep -vi '/qt/' | paste -sd:)
unset QT_PLUGIN_PATH QML2_IMPORT_PATH QT_ROOT_DIR LD_LIBRARY_PATH
export PATH LOCUTURA_HOME="$place/home" LOCUTURA_LOG=info
# The runners for Windows have a desktop. Those for Linux do not.
if [[ $archive != *.zip ]]; then export QT_QPA_PLATFORM=offscreen; fi

./locutura settings offline true
./locutura downloads
./locutura bench --auto 1500
./locutura quit

# The window: it has to come up and be there after ten seconds, without a word of complaint from Qt.
./locutura-window > window.log 2>&1 & window=$!
sleep 10
kill -0 "$window" || { cat window.log; echo "The window has ended by itself." >&2; exit 1; }
./locutura status
if [[ $archive == *.zip ]]; then
    # A program that runs and is content may still show nothing. What a window looks like is up to
    # scripts/check-desktop.sh; here it is enough that the packed one has any.
    powershell -NoProfile -Command 'if ((Get-Process locutura-window).MainWindowHandle -eq 0) { exit 1 }' ||
        { cat window.log; echo "The program runs, but no window can be seen." >&2; exit 1; }
    # What a player sees after the first double click, to be looked at by people.
    powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$sources/scripts/photograph-desktop.ps1")" \
        "$(cygpath -w "$sources/dist/first-start.png")"
fi
kill "$window" || true
./locutura quit || true
# Without a desktop there is no tray, and Qt says so at length.
if grep -vE 'SystemTrayIcon|native Menu' window.log | grep -iE 'error|not installed|cannot|failed'; then echo "Qt has complained." >&2; exit 1; fi
echo "The package works."
