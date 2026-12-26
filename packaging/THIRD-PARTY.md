# What this package contains besides Locutura

Locutura itself is under the MIT licence, see `LICENSE.txt`. The package also holds these parts, each
under its own licence.

| Part | By | Licence | Where |
|---|---|---|---|
| Qt 6 | The Qt Company and others | LGPL-3.0, `LGPL-3.0.txt` and `GPL-3.0.txt` | the Qt libraries and the folders with its plug-ins and QML modules |
| ONNX Runtime | Microsoft | MIT, `onnxruntime.txt` | `files/onnxruntime` |
| PP-OCRv6 | the PaddlePaddle authors | Apache-2.0, `Apache-2.0.txt` | `files/reading` |
| Phonon 31M and its voices | Gradium; builds on Pocket TTS and Mimi by Kyutai; converted by onnx-community | Apache-2.0 | `files/phonon` |
| Chotu-TTS v0.3 | KingNish; made from synthetic speech of Kokoro-82M by hexgrad | Apache-2.0 | inside the program |
| CMU Pronouncing Dictionary | Carnegie Mellon University | BSD, `cmudict.txt` | inside the program |
| Lists of first names | from "Moby Words II" by Grady Ward, as published by the stdlib authors | public domain (PDDL-1.0, CC0-1.0) | inside the program |
| Rust crates | many people | `crates.txt` | inside the programs |
| Fonts and icons of the window | see `window.txt` | OFL-1.1 and ISC | inside the program |

**Qt** is linked dynamically and has not been changed. You may replace its libraries by your own build of the
same version. Its source is at <https://download.qt.io/official_releases/qt/>, in the folder of version @QT@.
