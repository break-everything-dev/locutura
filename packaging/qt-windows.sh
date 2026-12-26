#!/usr/bin/env bash
# Puts Qt and the C++ runtime beside the programs: qt-windows.sh FOLDER
set -euo pipefail
out=$1
windeployqt --release --qmldir crates/window/qml --no-translations --no-opengl-sw \
    --skip-plugin-types qmltooling,generic,networkinformation,tls "$out/locutura-window.exe"

# ONNX Runtime and Qt need Microsoft's C++ runtime. Beside the program it works without an installation.
studio=$("$PROGRAMFILES (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -latest -property installationPath)
runtime=$(ls -d "$(cygpath -u "$studio")"/VC/Redist/MSVC/*/x64/Microsoft.VC*.CRT | sort -V | tail -1)
cp "$runtime"/{msvcp140,msvcp140_1,msvcp140_2,vcruntime140,vcruntime140_1}.dll "$out/"
rm -f "$out"/vc_redist*.exe
