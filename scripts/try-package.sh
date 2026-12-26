#!/usr/bin/env bash
# Unpacks the archive in dist/ somewhere else and sees whether it works there without the internet and
# without anything that only the machine that built it has.
set -euo pipefail
cd "$(dirname "$0")/.."
sources=$PWD
on_a_build_server=${CI:-}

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

# Every licence that is named is there, and nothing is there that is not named.
grep -oE '`[A-Za-z0-9.-]+\.txt`' licences/THIRD-PARTY.md | tr -d '`' | sort -u | while read -r licence; do
    [[ -s "licences/$licence" || -s "$licence" ]] || { echo "The licence $licence is missing." >&2; exit 1; }
done
if grep -n '@' licences/THIRD-PARTY.md; then echo "The list of parts is not filled in." >&2; exit 1; fi
if [[ $archive == *.zip ]]; then
    known='^\./(locutura(-window)?\.exe|Qt6[A-Za-z0-9]+\.dll|(msvcp140(_[12])?|vcruntime140(_1)?)\.dll'
    known+='|files/onnxruntime/onnxruntime\.dll|(platforms|imageformats|iconengines|styles|qml)/.*\.dll)$'
else
    known='^\./(locutura(-window)?|qt/lib/lib(Qt6[A-Za-z0-9]+|icu(data|i18n|uc))\.so[.0-9]*'
    known+='|files/onnxruntime/libonnxruntime\.so[.0-9]*|qt/(plugins|qml)/.*\.so)$'
fi
strange=$(find . -type f \( -name '*.dll' -o -name '*.exe' -o -name '*.so*' -o -perm -u+x ! -name '*.*' \) | grep -vE "$known" || true)
[[ -z "$strange" ]] || { echo "Nobody has said what this is: $strange" >&2; exit 1; }

# Qt from the PATH would hide that one of its libraries is missing.
PATH=$(echo "$PATH" | tr ':' '\n' | grep -vi '/qt/' | paste -sd:)
unset QT_PLUGIN_PATH QML2_IMPORT_PATH QT_ROOT_DIR LD_LIBRARY_PATH
export PATH LOCUTURA_HOME="$place/home" LOCUTURA_LOG=info
# ONNX Runtime reports to Microsoft unless it is silenced, and is silent on build servers anyway. So this has to look
# like the computer of a player, or it would prove nothing.
unset CI GITHUB_ACTIONS TF_BUILD ORT_DISABLE_TELEMETRY ORT_RUNNING_UNIT_TESTS
if [[ $archive == *.zip ]]; then
    provider='{3a26b1ff-7484-7484-7484-15261f42614d}'
    MSYS_NO_PATHCONV=1 logman start locutura -p "$provider" 0xffffffffffffffff 0xff -o "$(cygpath -w "$place/reports.etl")" -ets
else
    export HOME="$place/person" XDG_CACHE_HOME="$place/person/.cache"
    mkdir -p "$XDG_CACHE_HOME"
fi
# The runners for Windows have a desktop. Those for Linux do not.
if [[ $archive != *.zip ]]; then export QT_QPA_PLATFORM=offscreen; fi

./locutura settings offline true
./locutura downloads
./locutura bench --auto 1500
./locutura quit

if [[ $archive == *.zip ]]; then
    MSYS_NO_PATHCONV=1 logman stop locutura -ets
    # The recording always has two lines of its own.
    MSYS_NO_PATHCONV=1 tracerpt "$(cygpath -w "$place/reports.etl")" -of CSV -o "$(cygpath -w "$place/reports.csv")" \
        -summary "$(cygpath -w "$place/reports.txt")" -y > /dev/null
    grep -q EventTrace "$place/reports.csv" || { echo "Nothing has been recorded." >&2; exit 1; }
    reports=$(grep -cvE '^ *(Event Name|EventTrace),' "$place/reports.csv" || true)
else
    reports=$(find "$HOME" -ipath '*microsoft*' | wc -l)
fi
[[ "$reports" == 0 ]] || { echo "ONNX Runtime has not been silent." >&2; exit 1; }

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
    place_of_window=$(powershell -NoProfile -Command '
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $handle = (Get-Process locutura-window).MainWindowHandle
        $place = [System.Windows.Automation.AutomationElement]::FromHandle($handle).Current.BoundingRectangle
        "{0} {1} {2} {3}" -f [int]$place.Left, [int]$place.Top, [int]$place.Width, [int]$place.Height')
    # shellcheck disable=SC2086 # Four numbers.
    powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$sources/scripts/photograph-desktop.ps1")" \
        "$(cygpath -w "$sources/dist/first-start.png")" ${place_of_window//$'\r'/}
fi

# Leaving: nothing may run any more, and nothing may be left. Only where nobody has a key of their own to lose.
if [[ -n "$on_a_build_server" ]]; then
    ./locutura uninstall --yes
    for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$window" 2>/dev/null || break; sleep 1; done
    if kill -0 "$window" 2>/dev/null; then echo "The window is still open." >&2; exit 1; fi
    if [[ -e "$LOCUTURA_HOME" ]]; then find "$LOCUTURA_HOME"; echo "Something was left behind." >&2; exit 1; fi
else
    kill "$window" || true
    ./locutura quit || true
fi
# Without a desktop there is no tray, and Qt says so at length.
if grep -vE 'SystemTrayIcon|native Menu' window.log | grep -iE 'error|not installed|cannot|failed'; then echo "Qt has complained." >&2; exit 1; fi
echo "The package works."
