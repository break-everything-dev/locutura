import QtQuick
import QtQuick.Templates as T
import Locutura

// Deleting everything that Locutura has stored: asking first, and then saying how it went.
Dialog {
    id: dialog

    required property Shell shell
    // asking, working, done or failed
    property string stage: "asking"
    property string why: ""
    // Whether the profiles stay.
    property bool keeps: false

    signal quitWanted

    title: stage === "done" ? "Everything has been deleted" : stage === "failed" ? "Not everything has been deleted" : "Delete everything?"
    yes: stage === "asking" ? "Delete it" : ""
    no: stage === "asking" ? "Cancel" : stage === "working" ? "" : "Quit Locutura"
    grave: true
    closePolicy: stage === "asking" ? T.Popup.CloseOnEscape : T.Popup.NoAutoClose

    onAboutToShow: stage = "asking"
    onAccepted: {
        // Accepting closes a dialog, but this one has still something to say.
        Qt.callLater(() => {
            open();
            stage = "working";
            shell.removeEverything(keeps);
        });
    }
    onRejected: {
        if (stage !== "asking")
            quitWanted();
    }

    Connections {
        target: dialog.shell

        function onRemoved(why: string) {
            dialog.why = why;
            dialog.stage = why === "" ? "done" : "failed";
        }
    }

    contentItem: Column {
        spacing: Theme.gap4

        Words {
            width: parent.width
            text: {
                switch (dialog.stage) {
                case "working":
                    return "One moment…";
                case "done":
                    return "Quit Locutura, and then delete the folder with the program. That is all.";
                case "failed":
                    return dialog.why;
                default:
                    return "The settings, everything that was fetched, the log and the key of your assistant are deleted, and the reading ends. That cannot be undone.";
                }
            }
        }

        Item {
            width: parent.width
            height: Math.max(words.implicitHeight, keeping.height)
            visible: dialog.stage === "asking"

            Words {
                id: words

                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - keeping.width - Theme.gap4
                text: "Keep the profiles of my games"
            }

            Switch {
                id: keeping

                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                label: words.text
                on: dialog.keeps
                onAsked: on => dialog.keeps = on
            }
        }
    }
}
