import QtQuick
import QtQuick.Templates as T
import Locutura

// A shortcut, recorded by pressing it.
Column {
    id: field

    required property Preferences preferences
    required property string key
    required property string title
    required property string value
    property real widest: 10000
    property string refused: ""

    spacing: Theme.gap1

    Row {
        spacing: Theme.gap1

        T.AbstractButton {
            id: button

            property bool listening: false

            implicitWidth: Math.max(Theme.sized(190), words.implicitWidth + 2 * Theme.gap4)
            implicitHeight: Theme.control
            hoverEnabled: true
            onClicked: {
                listening = !listening;
                field.refused = "";
            }
            onActiveFocusChanged: if (!activeFocus)
                listening = false
            Accessible.role: Accessible.Button
            Accessible.name: field.title + ": " + words.text
            Accessible.description: "Press to record another shortcut"

            // While it listens every key is for it, also those that would otherwise go on to the next field.
            Keys.priority: Keys.BeforeItem
            Keys.onPressed: event => {
                if (!listening) {
                    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                        click();
                    return;
                }
                event.accepted = true;
                if (event.key === Qt.Key_Escape) {
                    listening = false;
                    return;
                }
                const answer = field.preferences.record(field.key, event.key, event.modifiers);
                if (answer === "")
                    return;
                field.refused = answer === "ok" ? "" : answer;
                listening = answer !== "ok";
            }

            contentItem: Words {
                id: words

                text: button.listening ? "Press the keys…" : field.value === "" ? "Switched off" : field.value
                font: button.listening ? Theme.body : Theme.strong
                color: button.listening ? Theme.lampInk : field.value === "" ? Theme.soft : Theme.ink
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                Accessible.ignored: true
            }
            background: Rectangle {
                color: button.listening ? Theme.lamp : button.hovered ? Theme.hover : Theme.well
                radius: Theme.below
                border.width: Theme.line
                border.color: button.listening ? Theme.ink : Theme.edge
            }

            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }

            FocusRing {
                shown: button.visualFocus
                topLeftRadius: Theme.below + away
                topRightRadius: Theme.below + away
            }
        }

        IconButton {
            symbol: "x"
            tip: "Switch the shortcut for “" + field.title + "” off"
            enabled: field.value !== ""
            onClicked: field.preferences.write(field.key, "")
        }
    }

    Words {
        width: Math.min(field.widest, Theme.sized(300))
        visible: text !== ""
        text: field.refused
        font: Theme.small
        color: Theme.trouble
        Accessible.role: Accessible.AlertMessage
    }
}
