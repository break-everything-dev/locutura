import QtQuick
import QtQuick.Templates as T
import Locutura

// A button says what it does. `solid` is the main one of a page; there is at most one of them in sight.
T.Button {
    id: control

    // "solid", "outline" or "quiet"
    property string look: "outline"
    property string symbol: ""
    // Said by screen readers and shown under the mouse, where the words alone are not enough.
    property string tip: ""
    // On a dark ground by day as well: on the curtain and over the game.
    property bool onCurtain: false

    // As in `Pressable`.
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()

    readonly property bool solid: look === "solid"
    readonly property color words: solid ? (onCurtain ? Theme.lampInk : Theme.solidInk) : onCurtain ? Theme.curtainInk : Theme.ink

    implicitWidth: Math.max(implicitContentWidth + leftPadding + rightPadding, implicitHeight)
    implicitHeight: Math.max(Theme.control, implicitContentHeight + topPadding + bottomPadding)
    horizontalPadding: look === "quiet" ? Theme.gap3 : Theme.sized(18)
    verticalPadding: Theme.gap2
    spacing: Theme.gap2
    font: Theme.strong
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    Accessible.name: text
    Accessible.description: tip

    contentItem: Item {
        id: inside

        // What stands before the words.
        readonly property real before: control.symbol === "" ? 0 : sign.width + (control.text === "" ? 0 : control.spacing)

        // Rounded up, or the last word would not fit by a hair and go to the next line.
        implicitWidth: Math.ceil(before + label.implicitWidth) + 1
        implicitHeight: Math.max(sign.height, label.implicitHeight)

        Row {
            anchors.centerIn: parent
            spacing: control.spacing

            Icon {
                id: sign

                anchors.verticalCenter: parent.verticalCenter
                visible: control.symbol !== ""
                name: control.symbol
                size: Math.round(control.font.pixelSize * 1.15)
                color: control.words
            }

            Words {
                id: label

                anchors.verticalCenter: parent.verticalCenter
                visible: text !== ""
                width: Math.min(Math.ceil(implicitWidth), control.availableWidth - inside.before)
                text: control.text
                font: control.font
                color: control.words
                wrapMode: Text.Wrap
                horizontalAlignment: control.symbol === "" ? Text.AlignHCenter : Text.AlignLeft
                Accessible.ignored: true
            }
        }
    }

    background: Rectangle {
        topLeftRadius: Theme.above
        topRightRadius: Theme.above
        bottomLeftRadius: Theme.below
        bottomRightRadius: Theme.below
        color: {
            const lit = control.hovered || control.down;
            if (control.solid && control.onCurtain)
                return lit ? Theme.lampHover : Theme.lamp;
            if (control.solid)
                return lit ? Theme.solidHover : Theme.solid;
            if (control.onCurtain)
                return lit ? Theme.curtainOpen : "transparent";
            return lit ? Theme.hover : control.look === "outline" ? Theme.sheet : "transparent";
        }
        border.width: control.look === "outline" ? Theme.line : 0
        border.color: control.onCurtain ? Theme.curtainSoft : control.down ? Theme.ink : Theme.edge
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    FocusRing {
        shown: control.visualFocus
        border.color: control.onCurtain ? Theme.lamp : Theme.focus
    }

    Tip {
        words: control.tip
        shown: control.hovered && !control.down
    }
}
