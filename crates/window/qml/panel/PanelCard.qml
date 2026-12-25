pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The panel over the game. It lies on pictures of every colour, so it brings its own ground and a dark rim.
Rectangle {
    id: card

    required property Now now
    required property Shell shell
    readonly property var view: now.view

    // Which part is open: "voice", "next" or none. Only one at a time, so that the panel stays small.
    property string open: ""

    signal closed
    signal windowWanted(string page)
    signal markingWanted
    // The panel is being carried away, and this far since the last time.
    signal carried
    signal pulled(real across, real down)

    width: Theme.sized(468)
    implicitHeight: parts.implicitHeight + 2 * border.width
    color: Theme.ground
    border.width: 3
    border.color: Theme.curtain
    topLeftRadius: Theme.above + 3
    topRightRadius: Theme.above + 3
    bottomLeftRadius: Theme.below + 3
    bottomRightRadius: Theme.below + 3

    Play {
        id: play
    }

    readonly property var obstacle: play.view.obstacles[0] ?? null

    function help(key: string) {
        if (key === "voices" || key === "files")
            windowWanted("voices");
        else if (key === "box")
            markingWanted();
        else
            play.tryAgain();
    }

    Column {
        id: parts

        x: card.border.width
        y: card.border.width
        width: parent.width - 2 * x

        Rectangle {
            width: parent.width
            height: Theme.sized(46)
            color: Theme.curtain
            topLeftRadius: Theme.above
            topRightRadius: Theme.above

            DragHandler {
                target: null
                cursorShape: active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                onActiveChanged: if (active)
                    card.carried()
                // Measured on the panel, which moves along: what is left is what it still has to go.
                onCentroidChanged: if (active)
                    card.pulled(centroid.position.x - centroid.pressPosition.x, centroid.position.y - centroid.pressPosition.y)
            }

            Mark {
                id: mark

                x: Theme.gap4
                anchors.verticalCenter: parent.verticalCenter
                height: Theme.sized(22)
                speaking: card.view.speaking
            }

            Words {
                anchors.left: mark.right
                anchors.leftMargin: Theme.gap3
                anchors.right: more.left
                anchors.verticalCenter: parent.verticalCenter
                text: card.view.hurry !== "" ? card.view.hurry : card.view.state
                color: Theme.curtainInk
                font: Theme.strong
                wrapMode: Text.NoWrap
                elide: Text.ElideRight
            }

            IconButton {
                id: more

                anchors.right: close.left
                anchors.verticalCenter: parent.verticalCenter
                onCurtain: true
                symbol: "app-window"
                tip: "Open the window"
                onClicked: card.windowWanted("")
            }

            IconButton {
                id: close

                anchors.right: parent.right
                anchors.rightMargin: Theme.gap1
                anchors.verticalCenter: parent.verticalCenter
                onCurtain: true
                symbol: "x"
                tip: "Hide the panel"
                onClicked: card.closed()
            }
        }

        Column {
            x: Theme.gap4
            width: parent.width - 2 * Theme.gap4
            topPadding: Theme.gap3
            bottomPadding: Theme.gap4
            spacing: Theme.gap4

            Message {
                width: parent.width
                visible: card.shell.view.trouble !== ""
                words: card.shell.view.trouble
                button: card.shell.view.button
                trouble: true
                onPressed: card.shell.connectAgain()
            }

            Message {
                width: parent.width
                visible: card.obstacle !== null && card.shell.view.trouble === ""
                words: card.obstacle?.words ?? ""
                button: card.obstacle?.button ?? ""
                onPressed: card.help(card.obstacle.key)
            }

            StageCard {
                width: parent.width
                view: card.view
                inset: Theme.gap4
            }

            PlayControls {
                width: parent.width
                now: card.now
            }
        }

        Rule {}

        Fold {
            width: parent.width
            visible: card.view.whose !== ""
            title: card.view.whose
            value: card.view.voice.name
            open: card.open === "voice"
            onAsked: open => card.open = open ? "voice" : ""

            VoiceFold {
                width: parent.width
                now: card.now
            }
        }

        Rule {
            visible: card.view.whose !== ""
        }

        Fold {
            width: parent.width
            title: "When I press next"
            value: card.view.on_next_words.toLowerCase()
            open: card.open === "next"
            onAsked: open => card.open = open ? "next" : ""

            NextFold {
                width: parent.width
                now: card.now
            }
        }

        Rule {}

        Row {
            id: last

            readonly property real share: (width - 2 * Theme.gap4 - spacing) / 2

            width: parent.width
            padding: Theme.gap4
            topPadding: Theme.gap3
            bottomPadding: Theme.gap3
            spacing: Theme.gap2

            Button {
                width: last.share
                horizontalPadding: Theme.gap1
                symbol: "image"
                text: "Describe picture"
                tip: "Says what can be seen in the picture"
                enabled: card.view.reading
                onClicked: card.now.describe()
            }

            Button {
                width: last.share
                horizontalPadding: Theme.gap1
                symbol: "scan-text"
                text: "Text box…"
                tip: "Shows Locutura where the text is"
                enabled: card.view.reading
                onClicked: card.markingWanted()
            }
        }
    }

    component Rule: Rectangle {
        width: parent.width
        height: 1
        color: Theme.edge
        opacity: 0.5
    }
}
