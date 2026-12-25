pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Locutura

// Who can speak, and what can be fetched for it.
Page {
    id: page

    title: "Voices"

    Engines {
        id: engines
    }

    Card {
        width: page.room
        visible: engines.view.engines.length > 0

        Heading {
            width: parent.width
            text: "Who speaks"
        }

        Repeater {
            model: Rows {
                rows: engines.view.engines
            }

            T.AbstractButton {
                id: engine

                required property var row

                width: parent.width
                implicitHeight: words.implicitHeight + 2 * Theme.gap2
                hoverEnabled: true
                enabled: row.ready || row.key === "auto"
                text: row.name
                onClicked: engines.choose(row.key)
                Accessible.role: Accessible.RadioButton
                Accessible.name: row.name
                Accessible.description: row.summary + " " + row.lacks
                Accessible.checkable: true
                Accessible.checked: row.chosen

                contentItem: Item {
                    Rectangle {
                        id: dot

                        y: Theme.gap2 + Theme.sized(2)
                        width: Theme.sized(20)
                        height: width
                        radius: width / 2
                        color: Theme.well
                        border.width: Theme.line
                        border.color: Theme.edge
                        opacity: engine.enabled ? 1 : 0.45

                        Rectangle {
                            anchors.centerIn: parent
                            visible: engine.row.chosen
                            width: parent.width * 0.5
                            height: width
                            radius: width / 2
                            color: Theme.ink
                        }
                    }

                    Column {
                        id: words

                        anchors.left: dot.right
                        anchors.leftMargin: Theme.gap3
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter

                        Words {
                            width: parent.width
                            text: engine.row.name
                            font: Theme.strong
                            Accessible.ignored: true
                        }

                        Words {
                            width: parent.width
                            text: engine.row.summary
                            Accessible.ignored: true
                        }

                        Words {
                            width: parent.width
                            visible: text !== ""
                            text: engine.row.lacks
                            font: Theme.small
                            color: Theme.soft
                            Accessible.ignored: true
                        }
                    }
                }
                // Wider than the words, which stand in line with the title.
                background: Rectangle {
                    x: -Theme.gap2
                    width: engine.width + 2 * Theme.gap2
                    color: engine.hovered ? Theme.hover : "transparent"
                    radius: Theme.below
                }

                FocusRing {
                    shown: engine.visualFocus
                    away: 0
                }
            }
        }
    }

    Card {
        width: page.room
        visible: engines.view.downloads.length > 0
        spacing: Theme.gap4

        Heading {
            width: parent.width
            text: "What can be fetched"
        }

        Words {
            width: parent.width
            text: "Everything speaks and reads on this computer. It has to be fetched once; after that no line ever leaves it."
        }

        Message {
            width: parent.width
            visible: engines.view.offline
            words: "Locutura is offline, so nothing can be fetched."
            button: "Allow the internet"
            onPressed: engines.goOnline()
        }

        Repeater {
            model: Rows {
                rows: engines.view.downloads
            }

            Column {
                id: download

                required property int index
                required property var row

                width: parent.width
                spacing: Theme.gap4

                Rectangle {
                    visible: download.index > 0
                    width: parent.width
                    height: 1
                    color: Theme.hair
                }

                DownloadRow {
                    width: parent.width
                    row: download.row
                    offline: engines.view.offline
                    onFetched: engines.fetch(row.key)
                    onDiscarded: engines.discard(row.key)
                }
            }
        }
    }

    Card {
        width: page.room
        visible: engines.view.speaking !== ""

        Heading {
            width: parent.width
            text: "Listen to them"
        }

        VoiceTable {
            width: parent.width
            engine: engines.view.speaking
        }
    }
}
