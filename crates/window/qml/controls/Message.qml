import QtQuick
import Locutura

// A sentence on what has to be done, or on what went wrong, with a way out beside it.
Rectangle {
    id: message

    required property string words
    property string button: ""
    property bool trouble: false
    property bool closes: false

    signal pressed
    signal closed

    readonly property bool narrow: width < Theme.sized(520)

    implicitHeight: Math.max(sentence.implicitHeight, sentence.y + sentence.implicitHeight, action.visible ? action.y + action.height : 0) + Theme.gap3
    color: trouble ? Theme.troubleTint : Theme.hintTint
    radius: Theme.below
    Accessible.role: Accessible.AlertMessage
    Accessible.name: words

    Rectangle {
        width: Theme.sized(5)
        height: parent.height
        color: message.trouble ? Theme.trouble : Theme.lamp
        topLeftRadius: Theme.below
        bottomLeftRadius: Theme.below
    }

    Icon {
        id: sign

        x: Theme.gap5
        y: sentence.y + Theme.sized(1)
        name: message.trouble ? "circle-alert" : "info"
        color: message.trouble ? Theme.trouble : Theme.ink
    }

    Words {
        id: sentence

        x: sign.x + sign.width + Theme.gap3
        y: message.narrow || !action.visible ? Theme.gap3 : Math.max(Theme.gap3, (action.height + 2 * Theme.gap3 - implicitHeight) / 2)
        width: message.width - x - Theme.gap4 - (message.closes ? close.width : 0) - (action.visible && !message.narrow ? action.width + Theme.gap4 : 0)
        text: message.words
        Accessible.ignored: true
    }

    Button {
        id: action

        visible: message.button !== ""
        x: message.narrow ? sentence.x : message.width - width - Theme.gap3 - (message.closes ? close.width : 0)
        y: message.narrow ? sentence.y + sentence.implicitHeight + Theme.gap2 : Theme.gap3
        text: message.button
        onClicked: message.pressed()
    }

    IconButton {
        id: close

        visible: message.closes
        anchors.right: parent.right
        anchors.rightMargin: Theme.gap1
        y: Theme.gap1
        symbol: "x"
        tip: "Close this message"
        onClicked: message.closed()
    }
}
