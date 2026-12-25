import QtQuick
import Locutura

// How much of something is there.
Rectangle {
    id: progress

    // From 0 to 1.
    property real share: 0
    required property string label

    implicitHeight: Theme.sized(10)
    radius: height / 2
    color: Theme.well
    border.width: 1
    border.color: Theme.edge
    Accessible.role: Accessible.ProgressBar
    Accessible.name: label

    Rectangle {
        width: Math.max(parent.height, parent.width * Math.min(1, progress.share))
        height: parent.height
        radius: parent.radius
        color: Theme.ink
    }
}
