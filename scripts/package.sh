#!/usr/bin/env bash
# Makes the archive that players download, in dist/: the programs, Qt, ONNX Runtime, all networks and
# voices, and every licence. What it holds never has to fetch anything.
#
# Runs on Windows (Git's bash) and Linux. Needs Qt's tools in the PATH, cargo-about, and the internet for
# the files that `locutura fetch` takes from their pinned places.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
case "$(uname -s)" in
    MINGW* | MSYS*) system=windows exe=.exe ;;
    Linux) system=linux exe= ;;
    *) echo "There is no package for this system." >&2; exit 1 ;;
esac
name="locutura-$version-$system-x64"
out="dist/$name"
rm -rf "$out"
mkdir -p "$out/licences"

cargo build --release --locked -p locutura -p locutura-window
target=${CARGO_TARGET_DIR:-target}/release
cp "$target/locutura$exe" "$target/locutura-window$exe" "$out/"

"packaging/qt-$system.sh" "$out"

# The program fetches its own files, so they are pinned and checked in one place only.
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
LOCUTURA_HOME="$home" "$out/locutura$exe" fetch onnxruntime reading phonon
LOCUTURA_HOME="$home" "$out/locutura$exe" quit || true
mv "$home/models" "$out/files"

cp LICENSE "$out/LICENSE.txt"
cp packaging/licences/* "$out/licences/"
qt=$(qmake -query QT_VERSION)
[[ -e "packaging/qt/$qt.txt" ]] || { echo "Whose code is in Qt $qt? Run scripts/qt-notices.py $qt first." >&2; exit 1; }
cp "packaging/qt/$qt.txt" "$out/licences/qt.txt"
if [[ $system == linux ]]; then cp packaging/icu.txt "$out/licences/"; fi
# Lines that begin with "@linux" or "@windows" are for one of the two.
sed -E "s/@QT@/$qt/g; s/^@$system //; /^@(linux|windows) /d" packaging/THIRD-PARTY.md > "$out/licences/THIRD-PARTY.md"
cat crates/testkit/assets/fonts/*-LICENSE.txt > "$out/licences/made-up-game.txt"
cp crates/speech/data/words/LICENSE-CMUdict.txt "$out/licences/cmudict.txt"
cat crates/window/assets/fonts/LICENCE-* > "$out/licences/window.txt"
cargo about generate --workspace --locked packaging/crates.hbs --output-file "$out/licences/crates.txt"
cp "packaging/START-HERE-$system.txt" "$out/START-HERE.txt"

cd dist
if [[ $system == windows ]]; then
    rm -f "$name.zip" && 7z a -tzip -mx=7 -bso0 "$name.zip" "$name" && archive=$name.zip
else
    tar --owner=0 --group=0 --numeric-owner -czf "$name.tar.gz" "$name" && archive=$name.tar.gz
fi
sha256sum "$archive" | tee "$archive.sha256"
