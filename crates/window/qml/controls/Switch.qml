import QtQuick
import QtQuick.Templates as T
import Locutura

// On or off. It shows what the page says; a press only asks for the other.
T.AbstractButton {
    id: control

    property bool on: false
    // What it is for, since the words stand beside it.
    required property string label
    property string note: ""

    signal asked(bool on)

    implicitWidth: Theme.sized(54)
    implicitHeight: Theme.sized(32)
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    onClicked: asked(!on)
    // Qt knows switches by name only since 6.11.
    Accessible.role: Accessible.CheckBox
    Accessible.name: label
    Accessible.description: note
    Accessible.checkable: true
    Accessible.checked: on

    contentItem: Item {}
    background: Rectangle {
        radius: height / 2
        color: control.on ? Theme.ink : Theme.well
        border.width: Theme.line
        border.color: control.on ? Theme.ink : Theme.edge

        Rectangle {
            readonly property int margin: Theme.sized(5)

            x: control.on ? parent.width - width - margin : margin
            anchors.verticalCenter: parent.verticalCenter
            width: parent.height - 2 * margin
            height: width
            radius: width / 2
            color: control.on ? Theme.sheet : Theme.edge

            Icon {
                anchors.centerIn: parent
                visible: control.on
                name: "check"
                size: parent.width * 0.8
                color: Theme.ink
            }

            Behavior on x {
                NumberAnimation {
                    duration: Theme.quick
                }
            }
        }
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    FocusRing {
        shown: control.visualFocus
        radius: height / 2
        topLeftRadius: radius
        topRightRadius: radius
        bottomLeftRadius: radius
        bottomRightRadius: radius
    }
}
