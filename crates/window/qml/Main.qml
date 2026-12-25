pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// The program: a connection to the reader, an icon next to the clock, and three windows, each of which
// exists only while it can be seen. That keeps the program small while somebody plays.
Item {
    id: main

    // Started with `--hidden`, for instance together with the computer: there is only the icon next to the
    // clock until somebody wants more.
    property bool hidden: Application.arguments.includes("--hidden")

    readonly property alias shell: shell
    readonly property MainWindow window: windows.item as MainWindow
    readonly property Panel panel: panels.item as Panel
    readonly property MarkingWindow marker: markers.item as MarkingWindow

    function openWindow(page: string) {
        windows.active = true;
        if (page !== "")
            window.page = page;
        window.show();
        window.raise();
        window.requestActivate();
    }

    function togglePanel() {
        panels.active = !panels.active;
    }

    function mark() {
        // The panel would lie on the picture.
        panels.active = false;
        markers.active = true;
    }

    function quit() {
        leaving.start();
        shell.quit();
    }

    Shell {
        id: shell

        onTogglePanel: main.togglePanel()
        onComeForward: main.openWindow("")
        onNotice: words => main.window?.say(words)
        onFinished: Qt.quit()
    }

    // If the reader does not answer any more, it does not keep us either.
    Timer {
        id: leaving

        interval: 1500
        onTriggered: Qt.quit()
    }

    Loader {
        id: windows

        active: !main.hidden
        sourceComponent: MainWindow {
            shell: shell
            onMarkingWanted: main.mark()
            // Without an icon there would be no way back, so the window only becomes small.
            onHidden: tray.available || main.hidden ? Qt.callLater(() => windows.active = false) : showMinimized()
            onQuitWanted: main.quit()
        }
    }

    Loader {
        id: panels

        active: false
        sourceComponent: Panel {
            shell: shell
            onClosed: Qt.callLater(() => panels.active = false)
            onWindowWanted: page => main.openWindow(page)
            onMarkingWanted: Qt.callLater(main.mark)
        }
    }

    Loader {
        id: markers

        active: false
        sourceComponent: MarkingWindow {
            onFinished: Qt.callLater(() => markers.active = false)
        }
    }

    Tray {
        id: tray

        shell: shell
        onWindowWanted: main.openWindow("")
        onPanelWanted: main.togglePanel()
        onQuitWanted: main.quit()
    }
}
