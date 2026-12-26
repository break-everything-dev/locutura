pragma ComponentBehavior: Bound
import QtQml.Models
import QtQuick
import Locutura

// The program: a connection to the reader, an icon next to the clock, and three windows, each of which
// exists only while it can be seen. That keeps the program small while somebody plays.
//
// The windows are made by instantiators and not by loaders. A loader is an item, and Qt shows a window inside an
// item only when that item is shown in a window itself. This one never is.
Item {
    id: main

    // Started with `--hidden`, for instance together with the computer: there is only the icon next to the
    // clock until somebody wants more.
    property bool hidden: Application.arguments.includes("--hidden")

    readonly property alias shell: shell
    readonly property MainWindow window: windows.object as MainWindow
    readonly property Panel panel: panels.object as Panel
    readonly property MarkingWindow marker: markers.object as MarkingWindow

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
        waiting.start();
        shell.quit();
    }

    function leave() {
        if (window)
            window.leaving = true;
        Qt.quit();
    }

    Shell {
        id: shell

        onTogglePanel: main.togglePanel()
        onComeForward: main.openWindow("")
        onNotice: words => main.window?.say(words)
        onFinished: main.leave()
    }

    // If the reader does not answer any more, it does not keep us either.
    Timer {
        id: waiting

        interval: 1500
        onTriggered: main.leave()
    }

    Instantiator {
        id: windows

        active: !main.hidden
        delegate: MainWindow {
            shell: shell
            onMarkingWanted: main.mark()
            // Without an icon there would be no way back, so the window only becomes small.
            onHidden: tray.available || main.hidden ? Qt.callLater(() => windows.active = false) : showMinimized()
            onQuitWanted: main.quit()
        }
    }

    Instantiator {
        id: panels

        active: false
        delegate: Panel {
            shell: shell
            onClosed: Qt.callLater(() => panels.active = false)
            onWindowWanted: page => main.openWindow(page)
            onMarkingWanted: Qt.callLater(main.mark)
        }
    }

    Instantiator {
        id: markers

        active: false
        delegate: MarkingWindow {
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
