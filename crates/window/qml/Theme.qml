pragma Singleton
import QtQuick
import Locutura

// Every colour, letter, size and duration of the window. Nothing else in QML has numbers of its own for
// them. The colours come from model/colours.rs, where their contrast is tested.
QtObject {
    id: theme

    readonly property Look look: Look {
        systemDark: Application.styleHints.colorScheme === Qt.Dark
    }
    readonly property var colours: look.view.colours

    readonly property bool dark: colours.dark
    readonly property color ground: colours.ground
    readonly property color sheet: colours.sheet
    readonly property color well: colours.well
    readonly property color ink: colours.ink
    readonly property color soft: colours.soft
    readonly property color edge: colours.edge
    readonly property color hair: colours.hair
    readonly property color hover: colours.hover
    readonly property color curtain: colours.curtain
    readonly property color curtainOpen: colours.curtain_open
    readonly property color curtainInk: colours.curtain_ink
    readonly property color curtainSoft: colours.curtain_soft
    readonly property color lampOut: colours.lamp_out
    readonly property color lamp: colours.lamp
    readonly property color lampHover: colours.lamp_hover
    readonly property color lampInk: colours.lamp_ink
    readonly property color solid: colours.solid
    readonly property color solidHover: colours.solid_hover
    readonly property color solidInk: colours.solid_ink
    readonly property color focus: colours.focus
    readonly property color good: colours.good
    readonly property color trouble: colours.trouble
    readonly property color troubleTint: colours.trouble_tint
    readonly property color hintTint: colours.hint_tint

    // The name plate of somebody; -1 is the narrator. After ten people the colours begin again: the name
    // is always written on them.
    function plate(colour: int): var {
        return colour < 0 ? colours.narrator : colours.plates[colour % colours.plates.length];
    }

    // ---- letters ----
    readonly property FontLoader regularFile: FontLoader {
        source: "qrc:/locutura/assets/fonts/AtkinsonHyperlegibleNext_400Regular.ttf"
    }
    readonly property FontLoader strongFile: FontLoader {
        source: "qrc:/locutura/assets/fonts/AtkinsonHyperlegibleNext_600SemiBold.ttf"
    }
    readonly property FontLoader titleFile: FontLoader {
        source: "qrc:/locutura/assets/fonts/Grenze_700Bold.ttf"
    }
    readonly property FontLoader symbolFile: FontLoader {
        source: "qrc:/locutura/assets/fonts/LocuturaSymbols.ttf"
    }

    // Letters, and whatever is as large as they are, follow the size that the player has chosen.
    readonly property real letters: look.view.letters
    function sized(pixels: real): int {
        return Math.round(pixels * letters);
    }

    function written(pixels: real): font {
        return Qt.font({
            family: regularFile.font.family,
            pixelSize: sized(pixels)
        });
    }
    function strongly(pixels: real): font {
        return Qt.font({
            family: strongFile.font.family,
            pixelSize: sized(pixels),
            weight: Font.DemiBold
        });
    }
    function titled(pixels: real): font {
        return Qt.font({
            family: titleFile.font.family,
            pixelSize: sized(pixels),
            weight: Font.Bold
        });
    }

    readonly property font small: written(15)
    readonly property font smallStrong: strongly(15)
    readonly property font body: written(17)
    readonly property font strong: strongly(17)
    readonly property font large: written(20)
    readonly property font largeStrong: strongly(20)
    // What the game says.
    readonly property font spoken: written(22)
    readonly property font name: titled(23)
    readonly property font heading: titled(27)
    readonly property font page: titled(42)

    // ---- sizes ----
    readonly property int gap1: 4
    readonly property int gap2: 8
    readonly property int gap3: 12
    readonly property int gap4: 16
    readonly property int gap5: 24
    readonly property int gap6: 36
    readonly property int control: sized(44)
    readonly property int icon: sized(20)
    // Whatever can be pressed is shaped like a footlight: round above, nearly square below.
    readonly property int above: 12
    readonly property int below: 4
    readonly property int line: 2

    // ---- motion ----
    readonly property bool still: look.view.less_motion
    readonly property int quick: still ? 0 : 110
    readonly property int calm: still ? 0 : 220
}
