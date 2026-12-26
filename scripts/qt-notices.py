#!/usr/bin/env python3
"""Writes down whose code is inside Qt, with their licences: qt-notices.py VERSION

Qt lists the code of others in files called `qt_attribution.json` in its sources. This reads them for one version, for
the parts of Qt that our packages hold, and writes `packaging/qt/VERSION.txt`, which goes into the package.
`scripts/package.sh` asks for it by the version of Qt that it packs. Needs git and the internet; run by hand after every
change of the version.
"""

import json
import posixpath
import re
import subprocess
import sys
import tempfile
from pathlib import Path

MODULES = ["qtbase", "qtdeclarative", "qtsvg", "qtwayland"]
# Parts of Qt that are in none of our packages, or that belong to other systems.
ELSEWHERE = {"qtsql", "qttestlib", "qttest", "qtbuildsystem", "qtcmake", "qtqmake", "qdoc"}
ELSEWHERE_BY_ID = re.compile(r"android|gradle|wasm|emscripten|sqlite|cocoa|macos|cmake|kwin$", re.I)


def git(folder: Path, *words: str) -> bytes:
    return subprocess.run(["git", "-C", str(folder), *words], check=True, stdout=subprocess.PIPE).stdout


def as_list(value) -> list[str]:
    return [value] if isinstance(value, str) else list(value or [])


def main() -> None:
    version = sys.argv[1]
    parts, texts = [], []
    with tempfile.TemporaryDirectory() as place:
        for module in MODULES:
            source = Path(place) / module
            address = f"https://github.com/qt/{module}"
            clone = ["git", "-c", "gc.auto=0", "clone", "-q", "--filter=blob:none", "--no-checkout", "--depth", "1", "--branch", f"v{version}"]
            subprocess.run([*clone, address, str(source)], check=True)
            names = git(source, "ls-tree", "-r", "--name-only", "HEAD").decode().splitlines()
            # All at once, or git would fetch them one by one.
            wanted = [name for name in names if re.search(r"qt_attribution\.json$|LICEN[CS]E|COPYING|COPYRIGHT|FTL|MLA", name)]
            git(source, "checkout", "HEAD", "--", *wanted)
            for name in sorted(name for name in names if name.endswith("qt_attribution.json")):
                found = json.loads((source / name).read_text(encoding="utf-8"), strict=False)
                for part in found if isinstance(found, list) else [found]:
                    if "libs" not in as_list(part.get("QtParts", "libs")):
                        continue
                    if part.get("QDocModule", "").lower() in ELSEWHERE or ELSEWHERE_BY_ID.search(part["Id"]):
                        continue
                    parts.append((module, part, licences(source, posixpath.dirname(name), part, names)))
    lines = [
        f"Code of others inside Qt {version}",
        "",
        "Qt itself is under the LGPL, see THIRD-PARTY.md. The libraries of Qt that come with Locutura also hold the",
        "following. Not everything is in every package. The licences stand at the end, by their numbers.",
        "",
    ]
    for module, part, own in sorted(parts, key=lambda it: it[1]["Name"].lower()):
        numbers = []
        for text in own:
            if text not in texts:
                texts.append(text)
            numbers.append(str(texts.index(text) + 1))
        if not numbers:
            raise SystemExit(f"There is no licence for {part['Id']} in {module}.")
        lines += ["-" * 100, " ".join(filter(None, [part["Name"], part.get("Version")])), ""]
        lines += [part["Homepage"]] if part.get("Homepage") else []
        lines += [f"In {module}. {' '.join(part.get('QtUsage', '').split())}".strip()]
        lines += [f"Licence: {part.get('LicenseId') or part['License']}, see {', '.join(numbers)}"]
        lines += [line.strip() for text in as_list(part.get("Copyright")) for line in text.splitlines() if line.strip()]
        lines += [""]
    for number, text in enumerate(texts, 1):
        lines += ["=" * 100, f"Licence {number}", "", text, ""]
    file = Path(__file__).parent.parent / "packaging" / "qt" / f"{version}.txt"
    file.parent.mkdir(exist_ok=True)
    file.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(f"{file}: {len(parts)} parts, {len(texts)} licences, {file.stat().st_size // 1000} kB")


def licences(source: Path, folder: str, part: dict, names: list[str]) -> list[str]:
    """The texts that the part names, or else those that Qt keeps for the licences it is under."""
    named = [*as_list(part.get("LicenseFile")), *as_list(part.get("LicenseFiles"))]
    # Beside the list, or in the folder that it is about.
    folders = [folder, posixpath.join(folder, part.get("Path", ""))]
    places = [[posixpath.normpath(posixpath.join(folder, name)) for folder in folders] for name in named]
    files = [next((place for place in either if place in names), "") for either in places]
    if not any(files):
        words = re.findall(r"[A-Za-z0-9.+-]+", part.get("LicenseId", ""))
        files = [f"LICENSES/{word}.txt" for word in words if word not in ("OR", "AND", "WITH")]
    found = []
    for file in files:
        path = source / file
        if file and not path.exists() and file in names:
            git(source, "checkout", "HEAD", "--", file)
        if path.is_file():
            found.append(path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip("\n"))
    return found


if __name__ == "__main__":
    main()
