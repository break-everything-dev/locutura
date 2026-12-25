pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The edge of the stage. As many lamps are lit as there are words said.
Rectangle {
    id: boards

    // From 0 to 1.
    property real lit: 0
    readonly property int lamp: Theme.sized(9)
    readonly property int count: Math.max(8, Math.floor((width - 2 * Theme.gap4) / (2 * lamp)))
    readonly property int lamps: Math.round((Theme.still && lit > 0 ? 1 : lit) * count)

    implicitHeight: Theme.sized(26)
    color: Theme.curtain
    Accessible.ignored: true

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.sized(5)
        spacing: boards.lamp

        Repeater {
            model: boards.count

            Rectangle {
                required property int index

                width: boards.lamp
                height: Theme.sized(13)
                topLeftRadius: width / 2
                topRightRadius: width / 2
                color: index < boards.lamps ? Theme.lamp : Theme.lampOut
            }
        }
    }
}
