#!/usr/bin/env bash
# Puts the parts of Qt that the window needs beside the program: qt-linux.sh FOLDER
set -euo pipefail
out=$1
qt=$(qmake -query QT_INSTALL_PREFIX)
libexec=$(qmake -query QT_INSTALL_LIBEXECS)
mkdir -p "$out/qt/lib" "$out/qt/plugins" "$out/qt/qml"

for plugin in platforms/libqxcb.so platforms/libqwayland.so platforms/libqoffscreen.so \
    xcbglintegrations wayland-graphics-integration-client wayland-shell-integration \
    wayland-decoration-client imageformats/libqsvg.so iconengines platforminputcontexts platformthemes; do
    [[ -e "$qt/plugins/$plugin" ]] || continue
    mkdir -p "$out/qt/plugins/$(dirname "$plugin")"
    cp -r "$qt/plugins/$plugin" "$out/qt/plugins/$(dirname "$plugin")/"
done

# The QML modules that our files import, and those that they import in turn.
"$libexec/qmlimportscanner" -rootPath crates/window/qml -importPath "$qt/qml" |
    python3 -c '
import json, sys
for module in json.load(sys.stdin):
    if module.get("type") == "module" and module.get("path"):
        print(module["path"])' | sort -u | while read -r folder; do
    place="$out/qt/qml/${folder#"$qt/qml/"}"
    mkdir -p "$place"
    find "$folder" -maxdepth 1 -type f ! -name '*.qmltypes' -exec cp {} "$place/" \;
done

# The libraries that all of these need, as long as they are Qt's own; the rest belongs to the system.
for _ in 1 2 3; do
    find "$out" -type f \( -name '*.so*' -o -name locutura-window \) -print0 |
        LD_LIBRARY_PATH="$qt/lib" xargs -0 ldd 2>/dev/null |
        sed -n "s|.* => \($qt/lib/[^ ]*\) .*|\1|p" | sort -u | while read -r library; do
        cp -Lu "$library" "$out/qt/lib/"
    done
done

printf '[Paths]\nPrefix = qt\nLibraries = lib\nPlugins = plugins\nQmlImports = qml\n' > "$out/qt.conf"
patchelf --set-rpath '$ORIGIN/qt/lib' "$out/locutura-window"
