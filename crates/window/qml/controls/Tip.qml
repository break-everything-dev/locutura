import QtQuick
import QtQuick.Templates as T
import Locutura

// A few words under the mouse.
T.ToolTip {
    id: tip

    property string words: ""
    property bool shown: false

    visible: shown && words !== ""
    delay: 600
    margins: Theme.gap2
    x: parent ? Math.round((parent.width - implicitWidth) / 2) : 0
    y: -implicitHeight - Theme.gap2
    padding: Theme.gap2
    leftPadding: Theme.gap3
    rightPadding: Theme.gap3
    implicitWidth: Math.min(label.implicitWidth, Theme.sized(300)) + leftPadding + rightPadding
    implicitHeight: label.height + topPadding + bottomPadding
    closePolicy: T.Popup.NoAutoClose

    contentItem: Words {
        id: label

        text: tip.words
        font: Theme.small
        color: Theme.sheet
        Accessible.ignored: true
    }
    background: Rectangle {
        color: Theme.ink
        radius: Theme.below
    }
}
