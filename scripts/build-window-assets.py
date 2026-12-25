#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools==4.60.1", "pillow==12.0.0", "resvg-py==0.6.0"]
# ///
"""Makes the files in crates/window/assets, and the painting of the game that does not exist.

The packages with the letters are fixed by version and checksum. The symbols are cut down to those in SYMBOLS,
whose names `Icon.qml` uses: add one there and here, and run this again. Icons and painting come from the SVG
files that lie beside them.
"""

import hashlib
import io
import json
import tarfile
import urllib.request
from pathlib import Path

import resvg_py
from fontTools import subset
from fontTools.ttLib import TTFont
from PIL import Image

REGISTRY = "https://registry.npmjs.org"
ATKINSON = (
    "@expo-google-fonts/atkinson-hyperlegible-next/-/atkinson-hyperlegible-next-0.4.1.tgz",
    "9c98b93e3f7dd7d7819f9c439aac9fb5b5466781fa1eb002caeb52eb7cb15ce8",
)
GRENZE = (
    "@expo-google-fonts/grenze/-/grenze-0.4.2.tgz",
    "7807e4e0e88c2fc712f20492f2b04f7fa50e343d01be74f5ea36a024ec941a7e",
)
LUCIDE = (
    "lucide-static/-/lucide-static-1.96.0.tgz",
    "55faf332b704730797ac13af8158324f35ac6e700076f9850c537d342a21ee58",
)

SYMBOLS = """
    app-window arrow-left audio-lines book-open-text camera check chevron-down chevron-right circle-alert
    circle-question-mark copy download ear equal-approximately external-link eye gauge image info keyboard
    lock lock-open pause pencil play plus power refresh-cw rotate-ccw scan-search scan-text search skip-forward
    trash-2 volume-2 wifi-off x
""".split()

WINDOW = Path(__file__).parent.parent / "crates" / "window"
ASSETS = WINDOW / "assets"
FONTS = ASSETS / "fonts"
SCENE = WINDOW / "src" / "testing" / "scene"
# Those that Qt picks from, and those that Windows wants in one file.
ICONS = (16, 32, 48, 256)
WINDOWS_ICONS = (16, 24, 32, 48, 64, 128, 256)


def fetch(package: tuple[str, str]) -> dict[str, bytes]:
    """The files of a package, by their paths in it."""
    path, checksum = package
    with urllib.request.urlopen(f"{REGISTRY}/{path}") as answer:
        content = answer.read()
    if hashlib.sha256(content).hexdigest() != checksum:
        raise SystemExit(f"{path} is not the file that it used to be.")
    with tarfile.open(fileobj=io.BytesIO(content)) as archive:
        files = ((entry.name, archive.extractfile(entry)) for entry in archive)
        return {name.removeprefix("package/"): file.read() for name, file in files if file}


def write(file: Path, content: bytes) -> None:
    file.write_bytes(content)
    print(f"{file.name}: {len(content):,} bytes")


def symbols(package: dict[str, bytes]) -> bytes:
    """Lucide's font with nothing in it but SYMBOLS, under a name of its own."""
    places = json.loads(package["font/codepoints.json"])
    font = TTFont(io.BytesIO(package["font/lucide.ttf"]))
    # Its ligatures, by which names turn into symbols, are damaged, and nobody here needs them.
    del font["GSUB"]
    options = subset.Options(name_IDs=["*"], notdef_outline=True, layout_features=[])
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=[places[name] for name in SYMBOLS])
    subsetter.subset(font)
    for entry in font["name"].names:
        if entry.nameID in (1, 4, 6, 16):
            entry.string = "LocuturaSymbols" if entry.nameID == 6 else "Locutura Symbols"
    result = io.BytesIO()
    font.save(result)
    print("The places of the symbols, for Icon.qml:")
    for name in SYMBOLS:
        print(f'        "{name}": "\\u{places[name]:04x}",')
    return result.getvalue()


def drawing(source: Path, width: int, height: int) -> bytes:
    """An SVG as a PNG. Its words are set in our own letters, whatever this computer has."""
    letters = [str(font) for font in FONTS.glob("*.ttf")]
    return bytes(
        resvg_py.svg_to_bytes(svg_path=str(source), width=width, height=height, skip_system_fonts=True, font_files=letters)
    )


def main() -> None:
    FONTS.mkdir(parents=True, exist_ok=True)
    atkinson, grenze, lucide = fetch(ATKINSON), fetch(GRENZE), fetch(LUCIDE)
    for folder in ("400Regular", "600SemiBold", "700Bold"):
        name = f"AtkinsonHyperlegibleNext_{folder}.ttf"
        write(FONTS / name, atkinson[f"{folder}/{name}"])
    write(FONTS / "Grenze_700Bold.ttf", grenze["700Bold/Grenze_700Bold.ttf"])
    write(FONTS / "LICENCE-Atkinson-Hyperlegible-Next-OFL.txt", atkinson["LICENSE_FONT"])
    write(FONTS / "LICENCE-Grenze-OFL.txt", grenze["LICENSE_FONT"])
    write(FONTS / "LocuturaSymbols.ttf", symbols(lucide))
    write(FONTS / "LICENCE-Lucide-ISC.txt", lucide["LICENSE"])

    logo = ASSETS / "locutura.svg"
    for size in ICONS:
        write(ASSETS / f"locutura-{size}.png", drawing(logo, size, size))
    icons = [Image.open(io.BytesIO(drawing(logo, size, size))) for size in WINDOWS_ICONS]
    icons[-1].save(ASSETS / "locutura.ico", append_images=icons[:-1], sizes=[icon.size for icon in icons])
    write(SCENE.with_suffix(".png"), drawing(SCENE.with_suffix(".svg"), 1600, 900))


main()
