import QtQuick
import Locutura

// A symbol by its name at lucide.dev. The symbols are letters of a font, so they are sharp at every size.
// They say nothing to a screen reader: that is up to whatever carries them.
//
// `scripts/build-window-assets.py` makes the font and prints this list.
Text {
    id: icon

    required property string name
    property real size: Theme.icon

    readonly property var places: ({
            "app-window": "\ue426",
            "arrow-left": "\ue048",
            "audio-lines": "\ue55a",
            "book-open-text": "\ue54a",
            "camera": "\ue064",
            "check": "\ue06c",
            "chevron-down": "\ue06d",
            "chevron-right": "\ue06f",
            "circle-alert": "\ue077",
            "circle-question-mark": "\ue082",
            "copy": "\ue09e",
            "download": "\ue0b2",
            "ear": "\ue382",
            "equal-approximately": "\ue634",
            "external-link": "\ue0b9",
            "eye": "\ue0ba",
            "gauge": "\ue1bf",
            "image": "\ue0f6",
            "info": "\ue0f9",
            "keyboard": "\ue284",
            "lock": "\ue10b",
            "lock-open": "\ue10c",
            "pause": "\ue12e",
            "pencil": "\ue1f9",
            "play": "\ue13c",
            "plus": "\ue13d",
            "power": "\ue140",
            "refresh-cw": "\ue145",
            "rotate-ccw": "\ue148",
            "scan-search": "\ue537",
            "scan-text": "\ue538",
            "search": "\ue151",
            "skip-forward": "\ue160",
            "trash-2": "\ue18e",
            "volume-2": "\ue1ab",
            "wifi-off": "\ue1af",
            "x": "\ue1b2"
        })

    text: places[name] ?? ""
    font.family: Theme.symbolFile.font.family
    font.pixelSize: size
    color: Theme.ink
    width: size
    height: size
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    Accessible.ignored: true
}
