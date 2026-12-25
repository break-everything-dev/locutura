pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Locutura

// The curtain on the left: where one can go, and how things stand there.
Rectangle {
    id: rail

    required property var pages
    required property string page
    property bool speaking: false

    signal asked(string page)

    implicitWidth: Theme.sized(214)
    color: Theme.curtain
    Accessible.role: Accessible.PageTabList
    Accessible.name: "Pages"

    Row {
        id: sign

        x: Theme.gap5
        y: Theme.gap5
        spacing: Theme.gap3

        Mark {
            height: Theme.sized(34)
            speaking: rail.speaking
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "Locutura"
            color: Theme.curtainInk
            font: Theme.titled(30)
            Accessible.ignored: true
        }
    }

    Column {
        anchors.top: sign.bottom
        anchors.topMargin: Theme.gap5
        width: parent.width

        Repeater {
            model: Rows {
                rows: rail.pages
            }

            T.AbstractButton {
                id: entry

                required property var row
                readonly property bool open: row.key === rail.page

                width: rail.width
                height: words.implicitHeight + 2 * Theme.gap3
                hoverEnabled: true
                text: row.title
                onClicked: rail.asked(row.key)
                Accessible.role: Accessible.PageTab
                Accessible.name: row.title
                Accessible.description: row.note
                Accessible.selected: open

                contentItem: Item {
                    Column {
                        id: words

                        x: Theme.gap5
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - Theme.gap3

                        Words {
                            width: parent.width
                            text: entry.row.title
                            color: Theme.curtainInk
                            font: entry.open ? Theme.largeStrong : Theme.large
                            Accessible.ignored: true
                        }

                        Words {
                            width: parent.width
                            visible: text !== ""
                            text: entry.row.note
                            color: Theme.curtainSoft
                            font: Theme.small
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            Accessible.ignored: true
                        }
                    }
                }
                background: Rectangle {
                    color: entry.open || entry.hovered ? Theme.curtainOpen : "transparent"

                    // The caret stands where one is.
                    Rectangle {
                        visible: entry.open
                        width: 5
                        height: parent.height
                        color: Theme.lamp
                    }
                }

                HoverHandler {
                    cursorShape: Qt.PointingHandCursor
                }

                FocusRing {
                    shown: entry.visualFocus
                    away: -5
                    border.color: Theme.lamp
                }
            }
        }
    }
}
