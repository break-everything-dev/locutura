import QtQuick
import QtQuick.Window
import Locutura

// The marking lies exactly on the game where the system says where that is, so that it feels like drawing
// on the game itself. Elsewhere it is a window like any other.
Window {
    id: marker

    signal finished

    readonly property var place: marking.view.place
    // Before Qt 6.11 nothing arrives as `undefined`.
    readonly property bool overGame: (place ?? null) !== null

    // Qt keeps the corner of every screen where the system has it, and scales what lies inside.
    function onScreen(place: var): rect {
        const holds = one => place.left >= one.virtualX && place.left < one.virtualX + one.width * one.devicePixelRatio && place.top >= one.virtualY && place.top < one.virtualY + one.height * one.devicePixelRatio;
        const screen = Application.screens.find(holds) ?? Application.screens[0];
        const scale = screen.devicePixelRatio;
        return Qt.rect(screen.virtualX + (place.left - screen.virtualX) / scale, screen.virtualY + (place.top - screen.virtualY) / scale, place.width / scale, place.height / scale);
    }

    title: "Mark the text box" // The system adds our name.
    flags: overGame ? Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint : Qt.Window
    width: Math.min(1180, Screen.width * 0.9)
    height: Math.min(860, Screen.height * 0.9)
    minimumWidth: 720
    minimumHeight: 560
    // Not before it is known where: a window that loses its frame while it can be seen ends up too low.
    visible: false
    onClosing: finished()

    readonly property bool placed: marking.view.placed

    onPlacedChanged: Qt.callLater(appear)

    function appear() {
        if (overGame) {
            const rect = onScreen(place);
            minimumWidth = 0;
            minimumHeight = 0;
            x = rect.x;
            y = rect.y;
            width = rect.width;
            height = rect.height;
        }
        show();
        // The arrow keys are for the frames now, not for the game.
        requestActivate();
    }

    Marking {
        id: marking

        onAccepted: marker.finished()
        Component.onCompleted: open(Math.round(marker.Screen.width * marker.Screen.devicePixelRatio))
    }

    MarkingBoard {
        anchors.fill: parent
        focus: true
        overGame: marker.overGame
        marking: marking
        onCancelled: marker.finished()
    }
}
