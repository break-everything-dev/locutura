import QtQuick
import QtQuick.Templates as T
import Locutura

T.ScrollBar {
    id: control

    implicitWidth: 14
    implicitHeight: 14
    padding: 3
    minimumSize: 0.08
    visible: size < 1
    Accessible.ignored: true

    contentItem: Rectangle {
        implicitWidth: 8
        implicitHeight: 8
        radius: 4
        color: control.pressed || control.hovered ? Theme.ink : Theme.edge
    }
}
