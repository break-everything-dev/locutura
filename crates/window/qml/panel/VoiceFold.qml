pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The voice of whoever speaks now: hear it, or have another one.
Column {
    id: fold

    required property Now now
    readonly property var voice: now.view.voice

    spacing: Theme.gap3

    Words {
        width: parent.width
        text: fold.voice.words
        color: Theme.soft
    }

    Flow {
        width: parent.width
        spacing: Theme.gap2

        Button {
            symbol: "ear"
            text: "Hear it"
            enabled: fold.voice.here
            onClicked: fold.now.hear()
        }

        Button {
            symbol: "refresh-cw"
            text: "Another voice"
            onClicked: fold.now.recast("another")
        }
    }

    SoundsWrong {
        width: parent.width
        onAsked: wanted => fold.now.recast(wanted)
    }
}
