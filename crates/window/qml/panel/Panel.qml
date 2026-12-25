import QtQuick
import QtQuick.Window
import Locutura

// The window that the panel lies in. It never takes the keyboard away from the game, and it exists only as
// long as it can be seen.
Window {
    id: panel

    required property Shell shell

    signal closed
    signal windowWanted(string page)
    signal markingWanted

    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "Locutura, panel"
    width: card.width
    height: Math.min(card.implicitHeight, Screen.height - 2 * Theme.gap5)
    visible: true

    // At first at the top right: most games write at the bottom.
    function settle() {
        const atFirst = {
            x: Screen.virtualX + Screen.width - width - Theme.gap5,
            y: Screen.virtualY + Theme.gap5
        };
        const place = shell.hasPanelPlace() ? {
            x: shell.panelX(),
            y: shell.panelY()
        } : atFirst;
        // Screens come and go: what lies outside of all of them could never be fetched back.
        const seen = Application.screens.some(one => place.x + width / 2 > one.virtualX && place.x + width / 2 < one.virtualX + one.width && place.y >= one.virtualY && place.y < one.virtualY + one.height - 60);
        x = seen ? place.x : atFirst.x;
        y = seen ? place.y : atFirst.y;
        placed = true;
    }

    property bool placed: false

    Component.onCompleted: settle()
    onXChanged: remember.restart()
    onYChanged: remember.restart()

    Timer {
        id: remember

        interval: 400
        onTriggered: if (panel.placed)
            panel.shell.placePanel(panel.x, panel.y)
    }

    Scroll {
        anchors.fill: parent

        PanelCard {
            id: card

            shell: panel.shell
            now: Now {}
            onClosed: panel.closed()
            onWindowWanted: page => panel.windowWanted(page)
            onMarkingWanted: panel.markingWanted()
            onCarried: panel.startSystemMove()
        }
    }
}
