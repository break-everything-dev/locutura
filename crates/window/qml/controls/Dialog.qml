import QtQuick
import QtQuick.Templates as T
import Locutura

// Something that has to be decided before anything else. Escape is always "no".
T.Dialog {
    id: dialog

    // The button that does it, and the one that does not.
    property string yes: ""
    property string no: "Cancel"
    // Whether something is lost for good. Then Enter alone does not do it.
    property bool grave: false

    parent: T.Overlay.overlay
    x: parent ? Math.round((parent.width - width) / 2) : 0
    y: parent ? Math.round((parent.height - height) / 2) : 0
    width: Math.min(Theme.sized(480), (parent?.width ?? 0) - 2 * Theme.gap5)
    height: Math.min(implicitHeight, (parent?.height ?? 0) - 2 * Theme.gap5)
    implicitHeight: implicitContentHeight + topPadding + bottomPadding + (header?.implicitHeight ?? 0) + (footer?.implicitHeight ?? 0)
    padding: Theme.gap5
    topPadding: Theme.gap3
    modal: true
    focus: true

    header: Heading {
        text: dialog.title
        leftPadding: Theme.gap5
        rightPadding: Theme.gap5
        topPadding: Theme.gap5
    }

    footer: Item {
        implicitHeight: buttons.implicitHeight + Theme.gap5
        visible: dialog.yes !== "" || dialog.no !== ""

        Flow {
            id: buttons

            x: Theme.gap5
            width: parent.width - 2 * Theme.gap5
            spacing: Theme.gap3

            Button {
                visible: dialog.yes !== ""
                focus: !dialog.grave
                look: "solid"
                text: dialog.yes
                onClicked: dialog.accept()
            }

            Button {
                visible: dialog.no !== ""
                focus: dialog.grave
                text: dialog.no
                onClicked: dialog.reject()
            }
        }
    }

    background: Rectangle {
        color: Theme.sheet
        topLeftRadius: Theme.above
        topRightRadius: Theme.above
        bottomLeftRadius: Theme.below
        bottomRightRadius: Theme.below
        border.width: Theme.dark ? Theme.line : 0
        border.color: Theme.edge
    }

    T.Overlay.modal: Rectangle {
        color: "#990a1a1c"
    }
}
