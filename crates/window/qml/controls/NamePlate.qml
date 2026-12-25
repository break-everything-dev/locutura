import QtQuick
import Locutura

// Somebody's name in their colour, as a game would show it.
Rectangle {
    id: plate

    required property string name
    required property int colour
    // Such as "thinks".
    property string manner: ""
    property font font: Theme.name
    property real widest: 10000

    readonly property var paint: Theme.plate(colour)

    implicitWidth: Math.min(widest, words.implicitWidth + 2 * words.x)
    implicitHeight: words.implicitHeight + Theme.sized(10)
    topLeftRadius: Theme.above
    topRightRadius: Theme.above
    bottomLeftRadius: Theme.below
    bottomRightRadius: Theme.below
    color: paint.ground
    Accessible.role: Accessible.StaticText
    Accessible.name: words.text

    Text {
        id: words

        x: Theme.sized(14)
        anchors.verticalCenter: parent.verticalCenter
        width: Math.min(implicitWidth, plate.width - 2 * x)
        text: plate.manner === "" ? plate.name : plate.name + " " + plate.manner
        textFormat: Text.PlainText
        elide: Text.ElideRight
        font: plate.font
        color: plate.paint.ink
        Accessible.ignored: true
    }
}
