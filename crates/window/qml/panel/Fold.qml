import QtQuick
import QtQuick.Templates as T
import Locutura

// A line that says how things stand and opens to change them.
Item {
    id: fold

    required property string title
    property string value: ""
    property bool open: false
    default property alias content: inside.data

    signal asked(bool open)

    implicitHeight: head.height + (open ? inside.childrenRect.height + Theme.gap4 : 0)
    clip: true

    T.AbstractButton {
        id: head

        width: parent.width
        height: Math.max(Theme.sized(46), words.implicitHeight + 2 * Theme.gap2)
        hoverEnabled: true
        text: fold.title
        onClicked: fold.asked(!fold.open)
        Accessible.role: Accessible.Button
        Accessible.name: fold.title
        // Qt Quick has no way of saying that something is unfolded, so the words do.
        Accessible.description: (fold.value === "" ? "" : fold.value + ", ") + (fold.open ? "open" : "closed")

        contentItem: Item {
            Words {
                id: words

                x: Theme.gap4
                width: parent.width - x - arrow.width - 2 * Theme.gap4
                anchors.verticalCenter: parent.verticalCenter
                text: fold.value === "" ? fold.title : fold.title + ": " + fold.value
                font: Theme.strong
                maximumLineCount: 2
                elide: Text.ElideRight
                Accessible.ignored: true
            }

            Icon {
                id: arrow

                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: Theme.gap4
                name: "chevron-down"
                rotation: fold.open ? 180 : 0
            }
        }
        background: Rectangle {
            color: head.hovered ? Theme.hover : "transparent"
        }

        HoverHandler {
            cursorShape: Qt.PointingHandCursor
        }

        FocusRing {
            shown: head.visualFocus
            away: -4
        }
    }

    Item {
        id: inside

        visible: fold.open
        x: Theme.gap4
        y: head.height
        width: parent.width - 2 * Theme.gap4
        height: childrenRect.height
    }

    Behavior on implicitHeight {
        NumberAnimation {
            duration: Theme.quick
        }
    }
}
