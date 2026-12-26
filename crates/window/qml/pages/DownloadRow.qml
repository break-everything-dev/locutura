import QtQuick
import Locutura

// Something that can be fetched: what for, how much, from whom, under which licence.
Item {
    id: entry

    required property var row
    property bool offline: false
    // In the first steps one button fetches everything.
    property bool buttons: true

    signal fetched
    signal discarded

    readonly property bool narrow: width < Theme.sized(520)

    implicitHeight: words.implicitHeight + (narrow && buttons ? action.height + Theme.gap2 : 0)

    Column {
        id: words

        width: parent.width - (entry.buttons && !entry.narrow ? action.width + Theme.gap4 : 0)
        spacing: Theme.gap1

        Words {
            width: parent.width
            text: entry.row.name
            font: Theme.strong
        }

        Words {
            width: parent.width
            text: entry.row.purpose
        }

        Words {
            width: parent.width
            text: entry.row.origin + ". Licence: " + entry.row.licence + "."
            font: Theme.small
            color: Theme.soft
        }

        Row {
            visible: entry.row.here
            spacing: Theme.gap1

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "check"
                size: Theme.sized(16)
                color: Theme.good
            }

            Words {
                text: entry.row.whence
                font: Theme.smallStrong
                color: Theme.good
            }
        }

        Column {
            width: parent.width
            visible: entry.row.coming
            topPadding: Theme.gap1
            spacing: Theme.gap1

            Progress {
                width: parent.width
                share: entry.row.share
                label: "Fetching " + entry.row.name + ": " + entry.row.progress
            }

            Words {
                text: entry.row.progress
                font: Theme.small
            }
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: entry.row.trouble
            color: Theme.trouble
        }
    }

    Button {
        id: action

        visible: entry.buttons && (!entry.row.here || entry.row.can_go)
        x: entry.narrow ? 0 : parent.width - width
        y: entry.narrow ? words.height + Theme.gap2 : 0
        symbol: entry.row.here ? "trash-2" : entry.row.coming ? "x" : "download"
        text: entry.row.here ? "Delete" : entry.row.coming ? "Stop" : entry.row.button
        enabled: entry.row.here || entry.row.coming || !entry.offline
        Accessible.description: entry.row.name
        onClicked: entry.row.here || entry.row.coming ? entry.discarded() : entry.fetched()
    }
}
