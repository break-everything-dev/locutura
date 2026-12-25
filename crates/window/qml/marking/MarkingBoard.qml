import QtQuick
import Locutura

// A picture of the game with the two frames on it, and a card that says what to do and what is read there.
//
// `overGame` is for a window that covers the game: the picture then fills it and the card lies on it, away
// from the frames. Otherwise the card stands above the picture.
FocusScope {
    id: board

    property bool overGame: false
    required property Marking marking
    readonly property var view: marking.view

    signal cancelled

    Accessible.role: Accessible.Pane
    Accessible.name: "Mark the text box"
    Keys.onEscapePressed: cancelled()

    Rectangle {
        anchors.fill: parent
        color: Theme.curtain
    }

    Item {
        id: picture

        readonly property real above: board.overGame ? 0 : card.height + 2 * Theme.gap4
        readonly property size room: Qt.size(board.width - (board.overGame ? 0 : 2 * Theme.gap4), board.height - above - (board.overGame ? 0 : Theme.gap4))
        readonly property real shape: sharp.implicitWidth > 0 ? sharp.implicitHeight / sharp.implicitWidth : 9 / 16

        width: Math.min(room.width, room.height / shape)
        height: width * shape
        x: Math.round((board.width - width) / 2)
        y: above + Math.round((room.height - height) / 2)

        Image {
            id: sharp

            anchors.fill: parent
            source: board.marking.picture
            Accessible.role: Accessible.Graphic
            Accessible.name: "A picture of the game"
        }

        // Dimmed, so that the frames stand out.
        Rectangle {
            anchors.fill: parent
            color: "#041012"
            opacity: 0.55
        }

        Words {
            anchors.centerIn: parent
            visible: sharp.status !== Image.Ready
            text: board.view.trouble === "" ? "Taking a picture of the game…" : ""
            color: Theme.curtainInk
            font: Theme.large
        }

        MouseArea {
            property point from

            anchors.fill: parent
            cursorShape: Qt.CrossCursor
            onPressed: mouse => {
                from = Qt.point(mouse.x / width, mouse.y / height);
                board.forceActiveFocus();
            }
            onPositionChanged: mouse => board.marking.draw(from.x, from.y, mouse.x / width, mouse.y / height)
            onReleased: board.marking.drawn()
        }

        MarkedFrame {
            which: "text"
            title: "Text box"
            titleAtEnd: true
            help: "Arrow keys move it, Shift and arrow keys change its size."
            frame: board.view.text
            active: board.view.active === "text"
            picture: picture
            source: board.marking.picture
            onChosen: board.marking.choose("text", false)
            onMoved: (across, down) => board.marking.shift("text", across, down)
            onStretched: (edgeX, edgeY, across, down) => board.marking.stretch("text", edgeX, edgeY, across, down)
            onDone: board.marking.readFrames()
        }

        MarkedFrame {
            which: "name"
            title: "Name"
            help: "Arrow keys move it, Shift and arrow keys change its size."
            frame: board.view.name
            active: board.view.active === "name"
            picture: picture
            source: board.marking.picture
            paint: Theme.curtainInk
            onChosen: board.marking.choose("name", false)
            onMoved: (across, down) => board.marking.shift("name", across, down)
            onStretched: (edgeX, edgeY, across, down) => board.marking.stretch("name", edgeX, edgeY, across, down)
            onDone: board.marking.readFrames()
        }
    }

    // It scrolls if even its short form would leave less than half of the board to the picture.
    Scroll {
        id: card

        // Out of the way of the text box, wherever that is.
        readonly property bool below: board.overGame && board.view.text.here && board.view.text.y < 0.4

        x: Math.round((board.width - width) / 2)
        y: below ? board.height - height - Theme.gap5 : board.overGame ? Theme.gap5 : Theme.gap4
        width: Math.min(Theme.sized(980), board.width - 2 * Theme.gap4)
        height: Math.min(contentHeight, board.height / 2)

        MarkingCard {
            width: card.width
            brief: board.height < Theme.sized(800)
            marking: board.marking
            focus: true
            onCancelled: board.cancelled()
            onPictureWanted: board.marking.newPicture(Math.round(board.Screen.width * board.Screen.devicePixelRatio))
        }
    }
}
