pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Locutura

// Everybody on the left, and the sheet of one of them on the right.
Item {
    id: part

    required property Cast cast

    // A sheet was opened that lies this far down, out of sight.
    signal wentDown(real to)

    // With large letters or in a small window the sheet stands below the list.
    readonly property bool wide: width > Theme.sized(660)
    readonly property int side: wide ? Math.min(Theme.sized(380), width * 0.44) : width

    implicitHeight: wide ? Math.max(people.implicitHeight, sheet.implicitHeight) : sheet.y + sheet.implicitHeight

    Card {
        id: people

        width: part.side
        inset: 0
        spacing: 0

        Repeater {
            id: repeater

            model: Rows {
                rows: part.cast.view.people
            }

            Item {
                id: entry

                required property int index
                required property var row
                readonly property T.AbstractButton opener: opener

                width: people.width
                height: Math.max(words.implicitHeight, hear.height) + 2 * Theme.gap3

                T.AbstractButton {
                    id: opener

                    anchors.fill: parent
                    hoverEnabled: true
                    text: entry.row.name
                    onClicked: {
                        part.cast.open(entry.row.key);
                        if (!part.wide)
                            part.wentDown(sheet.y);
                    }
                    Keys.onDownPressed: (repeater.itemAt(entry.index + 1) as Item)?.children[0].forceActiveFocus(Qt.TabFocusReason)
                    Keys.onUpPressed: (repeater.itemAt(entry.index - 1) as Item)?.children[0].forceActiveFocus(Qt.TabFocusReason)
                    Accessible.role: Accessible.ListItem
                    Accessible.name: entry.row.name
                    Accessible.description: entry.row.words
                    Accessible.selected: entry.row.open

                    background: Rectangle {
                        color: entry.row.open ? Theme.hover : opener.hovered ? Theme.well : "transparent"
                        topLeftRadius: entry.index === 0 ? Theme.above : 0
                        topRightRadius: topLeftRadius

                        Rectangle {
                            visible: entry.row.open
                            width: 5
                            height: parent.height
                            topLeftRadius: parent.topLeftRadius
                            color: Theme.ink
                        }
                    }

                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }

                    FocusRing {
                        shown: opener.visualFocus
                        away: -5
                    }
                }

                Rectangle {
                    visible: entry.index > 0
                    width: parent.width
                    height: 1
                    color: Theme.hair
                }

                Column {
                    id: words

                    x: Theme.gap4
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - hear.width - Theme.gap4
                    spacing: Theme.gap1

                    NamePlate {
                        widest: parent.width
                        name: entry.row.name
                        colour: entry.row.colour
                        font: Theme.titled(20)
                        Accessible.ignored: true
                    }

                    Row {
                        width: parent.width
                        spacing: Theme.gap1

                        Icon {
                            id: kept

                            visible: entry.row.kept
                            name: "lock"
                            size: Theme.sized(15)
                            color: Theme.soft
                        }

                        Words {
                            width: parent.width - (kept.visible ? kept.width + parent.spacing : 0)
                            text: entry.row.words
                            font: Theme.small
                            color: Theme.soft
                            Accessible.ignored: true
                        }
                    }
                }

                IconButton {
                    id: hear

                    anchors.right: parent.right
                    anchors.rightMargin: Theme.gap2
                    anchors.verticalCenter: parent.verticalCenter
                    enabled: entry.row.has_voice
                    symbol: "ear"
                    tip: "Hear " + entry.row.name
                    onClicked: part.cast.hear(entry.row.key)
                }
            }
        }
    }

    PersonSheet {
        id: sheet

        x: part.wide ? people.width + Theme.gap4 : 0
        y: part.wide ? 0 : people.height + Theme.gap4
        width: part.width - x
        visible: (part.cast.view.person ?? null) !== null
        cast: part.cast
        person: part.cast.view.person
    }
}
