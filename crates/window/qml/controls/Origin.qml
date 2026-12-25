import QtQuick
import Locutura

// How we know something: a sign, always with the words, and the reason under the mouse.
Item {
    id: origin

    // `documented`, `inferred`, `player` or `unknown`
    required property string basis
    required property string words
    property string why: ""

    readonly property var signs: ({
            "documented": "book-open-text",
            "inferred": "equal-approximately",
            "player": "pencil",
            "unknown": "circle-question-mark"
        })

    implicitWidth: row.width
    implicitHeight: row.height
    Accessible.role: Accessible.StaticText
    Accessible.name: why === "" ? words : words + ". " + why

    Row {
        id: row

        spacing: Theme.gap1

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: origin.signs[origin.basis] ?? ""
            size: Theme.sized(16)
            color: Theme.soft
        }

        Words {
            text: origin.words
            font: Theme.small
            color: Theme.soft
            Accessible.ignored: true
        }
    }
}
