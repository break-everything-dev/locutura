pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Locutura

// One of several, in a list that opens.
T.ComboBox {
    id: control

    // Each with `key` and `words`.
    required property var options
    property string chosen: ""
    required property string label

    signal asked(string key)

    readonly property string shown: options.find(one => one.key === chosen)?.words ?? ""

    model: options
    textRole: "words"
    valueRole: "key"
    currentIndex: options.findIndex(one => one.key === chosen)
    onActivated: index => {
        asked(options[index].key);
        // What is chosen is for the page to say.
        currentIndex = Qt.binding(() => options.findIndex(one => one.key === chosen));
    }

    implicitWidth: Theme.sized(300)
    implicitHeight: Theme.control
    leftPadding: Theme.gap3
    rightPadding: Theme.gap3 + Theme.icon + Theme.gap2
    font: Theme.body
    hoverEnabled: true
    opacity: enabled ? 1 : 0.45
    Accessible.role: Accessible.ComboBox
    Accessible.name: label
    Accessible.description: shown

    contentItem: Words {
        text: control.shown
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
        elide: Text.ElideRight
        Accessible.ignored: true
    }

    indicator: Icon {
        x: control.width - width - Theme.gap3
        anchors.verticalCenter: control.verticalCenter
        name: "chevron-down"
    }

    background: Rectangle {
        color: control.hovered ? Theme.hover : Theme.well
        radius: Theme.below
        border.width: Theme.line
        border.color: Theme.edge
    }

    delegate: T.ItemDelegate {
        id: entry

        required property int index
        required property var modelData

        width: ListView.view?.width ?? 0
        implicitHeight: Math.max(Theme.control, words.implicitHeight + 2 * Theme.gap2)
        highlighted: control.highlightedIndex === index
        text: modelData.words
        Accessible.role: Accessible.ListItem
        Accessible.name: text

        contentItem: Item {
            Words {
                id: words

                anchors.verticalCenter: parent.verticalCenter
                x: Theme.gap3
                width: parent.width - 3 * Theme.gap3 - Theme.icon
                text: entry.text
                font: entry.modelData.key === control.chosen ? Theme.strong : Theme.body
                Accessible.ignored: true
            }

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                anchors.right: parent.right
                anchors.rightMargin: Theme.gap3
                visible: entry.modelData.key === control.chosen
                name: "check"
            }
        }
        background: Rectangle {
            color: entry.highlighted ? Theme.hover : "transparent"
        }
    }

    popup: T.Popup {
        y: control.height + 2
        width: control.width
        implicitHeight: Math.min(list.contentHeight + 2 * padding, Theme.sized(320))
        padding: Theme.line
        margins: Theme.gap2

        contentItem: ListView {
            id: list

            clip: true
            implicitHeight: contentHeight
            model: control.popup.visible ? control.delegateModel : null
            currentIndex: control.highlightedIndex
            boundsBehavior: Flickable.StopAtBounds
            T.ScrollBar.vertical: ScrollBar {}
        }
        background: Rectangle {
            color: Theme.sheet
            radius: Theme.below
            border.width: Theme.line
            border.color: Theme.ink
        }
    }

    FocusRing {
        shown: control.visualFocus
        radius: Theme.below + away
        topLeftRadius: radius
        topRightRadius: radius
    }
}
