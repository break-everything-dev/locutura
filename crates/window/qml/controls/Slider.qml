import QtQuick
import QtQuick.Templates as T
import Locutura

// A number that is moved. The handle is a caret, like everything that marks a place here.
T.Slider {
    id: control

    // The number that counts. While somebody drags, the handle goes its own way.
    property real number: 0
    required property string label
    // The number as people read it.
    property string words: ""

    signal asked(real number)

    implicitWidth: Theme.sized(220)
    implicitHeight: Theme.sized(36)
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    value: number
    onMoved: asked(value)
    onPressedChanged: if (!pressed)
        value = Qt.binding(() => number)
    Accessible.name: label
    Accessible.description: words

    background: Item {
        Rectangle {
            id: groove

            y: Math.round((parent.height - height) / 2)
            width: parent.width
            height: Theme.sized(8)
            radius: height / 2
            color: Theme.well
            border.width: 1
            border.color: Theme.edge
        }

        Rectangle {
            y: groove.y
            width: control.handle.x + control.handle.width / 2
            height: groove.height
            radius: height / 2
            color: Theme.ink
        }
    }

    handle: Rectangle {
        x: control.leftPadding + control.visualPosition * (control.availableWidth - width)
        y: Math.round((control.height - height) / 2)
        width: Theme.sized(control.hovered || control.pressed ? 12 : 10)
        height: Theme.sized(28)
        topLeftRadius: width / 2
        topRightRadius: width / 2
        bottomLeftRadius: 2
        bottomRightRadius: 2
        color: Theme.ink
        border.width: 2
        border.color: Theme.sheet
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    FocusRing {
        shown: control.visualFocus
    }
}
