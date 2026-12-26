# What this package contains besides Locutura

Locutura itself is under the MIT licence, see `LICENSE.txt`. The package also holds these parts, each
under its own licence.

| Part | By | Licence | Where |
|---|---|---|---|
| Qt @QT@ | The Qt Company and others | LGPL-3.0, `LGPL-3.0.txt` and `GPL-3.0.txt`; the code of others inside it: `qt.txt` | the Qt libraries and the folders with its plug-ins and QML modules |
@linux | ICU 73 | Unicode, Inc., IBM and others | Unicode License, `icu.txt` | `qt/lib/libicu…` |
@windows | Runtime of Microsoft Visual C++ | Microsoft | the [terms of Visual Studio](https://visualstudio.microsoft.com/license-terms/) for files that may be passed on with a program | `msvcp140….dll`, `vcruntime140….dll` |
| ONNX Runtime 1.32.0 | Microsoft | MIT, with the licences of the code of others inside it: `onnxruntime.txt` | `files/onnxruntime` |
| PP-OCRv6 | the PaddlePaddle authors | Apache-2.0, `Apache-2.0.txt` | `files/reading` |
| Phonon 31M and its voices | Gradium; builds on Pocket TTS and Mimi by Kyutai; converted by onnx-community | Apache-2.0 | `files/phonon` |
| Chotu-TTS v0.3 | KingNish; made from synthetic speech of Kokoro-82M by hexgrad | Apache-2.0 | inside the program |
| CMU Pronouncing Dictionary | Carnegie Mellon University | BSD, `cmudict.txt` | inside the program |
| Lists of first names | from "Moby Words II" by Grady Ward, as published by the stdlib authors | public domain (PDDL-1.0, CC0-1.0) | inside the program |
| Rust crates | many people | `crates.txt` | inside the programs |
| Fonts and icons of the window: Atkinson Hyperlegible Next, Grenze, Lucide | see `window.txt` | OFL-1.1 and ISC, `window.txt` | inside `locutura-window` |
| Fonts of the made-up game that `locutura bench` plays: Nunito, Literata | see `made-up-game.txt` | OFL-1.1, `made-up-game.txt` | inside `locutura` |

**Qt** is linked dynamically and has not been changed. You may replace its libraries by your own build of the
same version. Its source is at <https://download.qt.io/official_releases/qt/>, in the folder of version @QT@, and at
<https://github.com/qt> under the tag `v@QT@`: the modules `qtbase`, `qtdeclarative` and `qtsvg`, and `qtwayland` in the
package for Linux. If neither has it any more, say so at <https://github.com/break-everything-dev/locutura/issues>.
