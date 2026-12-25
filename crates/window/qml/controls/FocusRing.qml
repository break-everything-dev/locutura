import QtQuick
import Locutura

// Around whatever has the keyboard. It stands a little away from the thing, so that it is seen on every
// colour.
Rectangle {
    property bool shown: false
    property int away: 3

    anchors.fill: parent
    anchors.margins: -away - border.width
    visible: shown
    color: "transparent"
    border.width: 3
    border.color: Theme.focus
    topLeftRadius: Theme.above + away
    topRightRadius: Theme.above + away
    bottomLeftRadius: Theme.below + away
    bottomRightRadius: Theme.below + away
    z: 1
}
