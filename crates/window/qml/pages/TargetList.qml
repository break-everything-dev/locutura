pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The windows that could be read. One press, and it is.
Column {
    id: list

    required property Play play
    // The profile to read them with. Empty for the one that fits.
    property string profile: ""

    // Looks as soon as the reader is there to be asked, and again when it has come back.
    readonly property bool connected: play.view.connected

    onConnectedChanged: {
        if (connected)
            play.lookAgain();
    }

    spacing: 0

    Words {
        width: parent.width
        visible: list.play.view.targets.length === 0
        text: "No window that could be a game. Start the game, then look again."
        color: Theme.soft
        bottomPadding: Theme.gap3
    }

    Column {
        width: parent.width
        visible: list.play.view.profiles.length > 0 && list.play.view.targets.length > 0
        spacing: Theme.gap1
        bottomPadding: Theme.gap3

        Words {
            width: parent.width
            text: "Read it with the profile"
            font: Theme.small
            color: Theme.soft
            Accessible.ignored: true
        }

        Choice {
            width: Math.min(implicitWidth, parent.width)
            label: "Profile"
            options: list.play.view.profiles
            chosen: list.profile
            onAsked: key => list.profile = key
        }
    }

    Repeater {
        model: Rows {
            rows: list.play.view.targets
        }

        Item {
            id: entry

            required property int index
            required property var row

            width: list.width
            height: Math.max(names.implicitHeight, choose.height) + 2 * Theme.gap3

            Rectangle {
                visible: entry.index > 0
                width: parent.width
                height: 1
                color: Theme.hair
            }

            Column {
                id: names

                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - choose.width - Theme.gap4

                Words {
                    width: parent.width
                    text: entry.row.title
                    font: entry.row.watched ? Theme.largeStrong : Theme.large
                }

                Words {
                    width: parent.width
                    text: entry.row.watched ? "Being read" : entry.row.program
                    font: Theme.small
                    color: entry.row.watched ? Theme.good : Theme.soft
                }
            }

            Button {
                id: choose

                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: entry.row.watched ? "Stop reading" : "Read this"
                Accessible.description: entry.row.title
                onClicked: entry.row.watched ? list.play.leave() : list.play.watch(entry.row.key, list.profile)
            }
        }
    }
}
