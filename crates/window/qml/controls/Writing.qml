import QtQuick
import QtQuick.Templates as T
import Locutura

// Room for a longer text.
T.TextArea {
    id: control

    required property string label

    implicitHeight: Math.max(Theme.sized(130), contentHeight + topPadding + bottomPadding)
    padding: Theme.gap3
    font: Theme.body
    color: Theme.ink
    selectionColor: Theme.lamp
    selectedTextColor: Theme.lampInk
    selectByMouse: true
    wrapMode: TextEdit.Wrap
    // In a text of several lines Tab leads on, too: nobody should be caught in here.
    KeyNavigation.priority: KeyNavigation.BeforeItem
    Keys.onTabPressed: nextItemInFocusChain(true)?.forceActiveFocus(Qt.TabFocusReason)
    Keys.onBacktabPressed: nextItemInFocusChain(false)?.forceActiveFocus(Qt.BacktabFocusReason)
    Accessible.role: Accessible.EditableText
    Accessible.multiLine: true
    Accessible.name: label

    Text {
        anchors.fill: parent
        padding: control.padding
        visible: control.text === "" && control.preeditText === ""
        text: control.placeholderText
        font: control.font
        color: Theme.soft
        wrapMode: Text.Wrap
        Accessible.ignored: true
    }

    background: Rectangle {
        color: Theme.well
        radius: Theme.below
        border.width: Theme.line
        border.color: control.activeFocus ? Theme.focus : Theme.edge
    }
}
