import QtQuick
import Qt.labs.platform as Desktop
import Locutura

// The icon next to the clock. As long as the program runs, this is the way back.
Desktop.SystemTrayIcon {
    id: tray

    required property Shell shell

    signal windowWanted
    signal panelWanted
    signal quitWanted

    visible: true
    tooltip: shell.view.tip
    icon.source: "qrc:/locutura/assets/locutura-32.png"
    onActivated: reason => {
        if (reason !== Desktop.SystemTrayIcon.Context)
            tray.windowWanted();
    }

    menu: Desktop.Menu {
        Desktop.MenuItem {
            text: "Open Locutura"
            onTriggered: tray.windowWanted()
        }
        Desktop.MenuItem {
            text: "Show or hide the panel"
            onTriggered: tray.panelWanted()
        }
        Desktop.MenuItem {
            text: tray.shell.view.pause
            onTriggered: tray.shell.togglePause()
        }
        Desktop.MenuSeparator {}
        Desktop.MenuItem {
            text: "Quit Locutura"
            onTriggered: tray.quitWanted()
        }
    }
}
