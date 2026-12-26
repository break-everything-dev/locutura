#!/usr/bin/env bash
# Unpacks the archive in dist/ somewhere else and sees whether it works there without the internet and
# without anything that only the machine that built it has.
set -euo pipefail
cd "$(dirname "$0")/.."

place=$(mktemp -d)
# What the reader has written down says why something went wrong. On Windows, a program that is just ending
# still holds its folder.
trap 'code=$?; [[ $code == 0 ]] || cat "$place"/home/*.log; cd /; sleep 2; rm -rf "$place" || true; exit $code' EXIT
shopt -s nullglob
archives=("$PWD"/dist/*.zip "$PWD"/dist/*.tar.gz)
archive=${archives[0]:?There is no archive in dist/. Run scripts/package.sh first.}
echo "$(basename "$archive"): $(($(stat -c %s "$archive") / 1000000)) MB"
if [[ $archive == *.zip ]]; then 7z x -bso0 -o"$place" "$archive"; else tar xzf "$archive" -C "$place"; fi
cd "$place"/locutura-*

# Qt from the PATH would hide that one of its libraries is missing.
PATH=$(echo "$PATH" | tr ':' '\n' | grep -vi '/qt/' | paste -sd:)
unset QT_PLUGIN_PATH QML2_IMPORT_PATH QT_ROOT_DIR LD_LIBRARY_PATH
export PATH LOCUTURA_HOME="$place/home" QT_QPA_PLATFORM=offscreen LOCUTURA_LOG=info

./locutura settings offline true
./locutura downloads
# no bench
for i in 1 2 3; do echo "quit $i"; ./locutura quit; ./locutura status || echo "status after quit: $?"; ./locutura downloads > /dev/null; ./locutura status; done
./locutura quit
echo "== as it was"; ls platforms
./locutura-window > first.log 2>&1 & first=$!
sleep 10
./locutura status || echo "status: $?"
powershell -Command "Get-Process | Where-Object { \$_.ProcessName -like 'locutura*' } | Format-List ProcessName, MainWindowTitle, Responding"
cat first.log
kill "$first"; sleep 1
echo "== on the desktop"; unset QT_QPA_PLATFORM

# The window: it has to come up and be there after ten seconds, without a word of complaint from Qt.
./locutura-window > window.log 2>&1 & window=$!
sleep 10
kill -0 "$window" || { cat window.log; echo "The window has ended by itself." >&2; exit 1; }
./locutura status
kill "$window" || true
./locutura quit || true
# Without a desktop there is no tray, and Qt says so at length.
if grep -vE 'SystemTrayIcon|native Menu' window.log | grep -iE 'error|not installed|cannot|failed'; then echo "Qt has complained." >&2; exit 1; fi
echo "The package works."
