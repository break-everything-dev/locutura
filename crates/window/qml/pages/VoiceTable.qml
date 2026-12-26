pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The voices of an engine, to listen to and to choose from. There may be hundreds of them.
Item {
    id: table

    required property string engine
    property string chosen: ""
    // Whether one can be taken, or only heard.
    property bool choosing: false

    signal asked(string voice)

    implicitHeight: sort.height + own.height + 2 * Theme.gap3 + Math.min(list.contentHeight, Theme.sized(420))

    VoiceList {
        id: voices

        engine: table.engine
        chosen: table.chosen
        sort: "all"
    }

    Segments {
        id: sort

        width: parent.width
        label: "Which voices"
        options: [
            {
                key: "all",
                words: "All"
            },
            {
                key: "women",
                words: "Women"
            },
            {
                key: "men",
                words: "Men"
            }
        ]
        value: voices.sort
        onAsked: key => voices.sort = key
    }

    Field {
        id: own

        anchors.top: sort.bottom
        anchors.topMargin: Theme.gap3
        width: parent.width
        label: "Words to hear"
        placeholderText: "Words to hear; without any, they say a sentence of their own"
    }

    ListView {
        id: list

        anchors.top: own.bottom
        anchors.topMargin: Theme.gap3
        anchors.bottom: parent.bottom
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: false
        model: Rows {
            rows: voices.view.voices
        }

        WheelHandler {
            onWheel: event => {
                const goal = list.contentY - (event.pixelDelta.y || event.angleDelta.y / 120 * Theme.sized(90));
                list.contentY = Math.max(0, Math.min(goal, list.contentHeight - list.height));
            }
        }

        ScrollBar {
            id: bar

            parent: list
            anchors.right: parent?.right
            height: list.height
            size: list.visibleArea.heightRatio
            position: list.visibleArea.yPosition
            onPositionChanged: if (pressed)
                list.contentY = position * list.contentHeight
        }

        delegate: Item {
            id: entry

            required property int index
            required property var row

            width: list.width - Theme.gap4
            height: Math.max(words.implicitHeight, hear.height) + 2 * Theme.gap2

            Rectangle {
                visible: entry.index > 0
                width: parent.width
                height: 1
                color: Theme.hair
            }

            Column {
                id: words

                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - hear.width - (take.visible ? take.width : 0) - 2 * Theme.gap3

                Words {
                    width: parent.width
                    text: entry.row.name
                    font: Theme.strong
                }

                Words {
                    width: parent.width
                    text: entry.row.words
                    font: Theme.small
                    color: Theme.soft
                }
            }

            Button {
                id: hear

                anchors.right: take.visible ? take.left : parent.right
                anchors.rightMargin: take.visible ? Theme.gap2 : 0
                anchors.verticalCenter: parent.verticalCenter
                symbol: "ear"
                text: "Hear"
                Accessible.description: entry.row.name
                onClicked: voices.hear(entry.row.key, own.text)
                onActiveFocusChanged: if (activeFocus)
                    list.positionViewAtIndex(entry.index, ListView.Contain)
            }

            Button {
                id: take

                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: table.choosing
                enabled: !entry.row.chosen
                text: entry.row.chosen ? "In use" : "Take"
                Accessible.description: entry.row.name
                onClicked: table.asked(entry.row.key)
            }
        }
    }
}
