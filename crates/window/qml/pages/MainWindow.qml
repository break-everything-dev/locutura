pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Templates as T
import Locutura

// The window with the pages.
Window {
    id: window

    required property Shell shell
    property string page: "play"
    property bool welcoming: !shell.isSettledIn()
    // Whether the whole program ends. Qt closes every window for that, and stays if one of them objects.
    property bool leaving: false

    signal markingWanted
    // Closed, while the reading goes on.
    signal hidden
    signal quitWanted

    function say(words: string) {
        notice.words = words;
        notice.visible = true;
    }

    title: "Locutura"
    width: Math.min(1160, Screen.width * 0.9)
    height: Math.min(800, Screen.height * 0.9)
    minimumWidth: 760
    minimumHeight: 540
    color: Theme.ground
    visible: true

    onClosing: close => {
        if (leaving)
            return;
        if (shell.knowsAboutClosing())
            return hidden();
        close.accepted = false;
        farewell.open();
    }

    Component.onCompleted: {
        shell.setLooking(true);
        const trouble = shell.desktopTrouble(Qt.platform.pluginName);
        if (trouble !== "")
            say(trouble);
    }
    Component.onDestruction: shell.setLooking(false)

    Rail {
        id: rail

        visible: !window.welcoming
        width: Math.min(implicitWidth, window.width * 0.3)
        height: parent.height
        pages: window.shell.view.pages
        page: window.page
        speaking: now.view.speaking
        onAsked: page => window.page = page
    }

    Now {
        id: now
    }

    Column {
        id: notices

        anchors.left: rail.visible ? rail.right : parent.left
        anchors.right: parent.right

        Message {
            width: parent.width
            visible: window.shell.view.trouble !== ""
            words: window.shell.view.trouble
            button: window.shell.view.button
            trouble: true
            onPressed: window.shell.connectAgain()
        }

        Message {
            id: notice

            width: parent.width
            visible: false
            words: ""
            trouble: true
            closes: true
            onClosed: visible = false
        }
    }

    Loader {
        id: content

        readonly property var pages: ({
                "play": play,
                "cast": cast,
                "voices": voices,
                "settings": settings
            })

        anchors.left: notices.left
        anchors.right: parent.right
        anchors.top: notices.bottom
        anchors.bottom: parent.bottom
        focus: true
        sourceComponent: window.welcoming ? welcome : pages[window.page]
    }

    Component {
        id: play

        PlayPage {
            onMarkingWanted: window.markingWanted()
            onPageWanted: page => window.page = page
        }
    }

    Component {
        id: cast

        CastPage {}
    }

    Component {
        id: voices

        VoicesPage {}
    }

    Component {
        id: settings

        SettingsPage {
            onRemovalWanted: removal.open()
        }
    }

    Component {
        id: welcome

        WelcomePage {
            onMarkingWanted: window.markingWanted()
            onFinished: window.welcoming = false
        }
    }

    Repeater {
        model: window.welcoming ? [] : window.shell.view.pages

        Item {
            id: way

            required property int index
            required property var modelData

            Shortcut {
                sequence: "Ctrl+" + (way.index + 1)
                onActivated: window.page = way.modelData.key
            }
        }
    }

    RemovalDialog {
        id: removal

        shell: window.shell
        onQuitWanted: window.quitWanted()
    }

    Dialog {
        id: farewell

        title: "The reading goes on"
        yes: "Keep reading"
        no: "Quit Locutura"
        closePolicy: T.Popup.NoAutoClose
        onAccepted: {
            window.shell.toldAboutClosing();
            window.hidden();
        }
        onRejected: window.quitWanted()

        contentItem: Words {
            // Windows 11 puts new icons away.
            readonly property string where: Qt.platform.os === "windows" ? "next to the clock, perhaps behind the small arrow" : "next to the clock"

            text: "This window closes, and Locutura stays " + where + ". A click there brings the window back, or ends the reading. You will not be asked again."
        }
    }
}
