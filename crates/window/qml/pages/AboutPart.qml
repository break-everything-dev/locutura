pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs as Desktop
import Locutura

// What is known about the game, and the ways to find out more.
Column {
    id: part

    required property Cast cast
    readonly property var about: research.view.about

    spacing: Theme.gap4

    Research {
        id: research

        game: part.cast.view.game
        onFound: game => part.cast.chooseGame(game)
    }

    Card {
        width: parent.width
        visible: part.about.known

        Words {
            width: parent.width
            visible: text !== ""
            text: part.about.setting
            font: Theme.large
        }

        Origin {
            visible: part.about.setting !== ""
            basis: part.about.setting_basis
            words: part.about.setting_origin
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: part.about.voiced
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: part.about.voiced_why
            font: Theme.small
            color: Theme.soft
        }

        Repeater {
            model: Rows {
                rows: part.about.sources
            }

            Row {
                id: source

                required property var row

                spacing: Theme.gap2

                Button {
                    look: "quiet"
                    symbol: "external-link"
                    text: source.row.key
                    tip: source.row.address
                    onClicked: Qt.openUrlExternally(source.row.address)
                }

                Words {
                    anchors.verticalCenter: parent.verticalCenter
                    text: source.row.licence
                    font: Theme.small
                    color: Theme.soft
                }
            }
        }
    }

    Card {
        width: parent.width

        Heading {
            width: parent.width
            text: "Look the game up"
        }

        Words {
            width: parent.width
            text: "Who is in it, how old they are and how they speak: databases of games know that about many of them. Only the title is sent. What you have decided yourself stays as it is."
        }

        Message {
            width: parent.width
            visible: part.about.offline
            words: "Locutura is offline. Switch that off in the settings to look something up."
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Field {
                id: title

                width: Math.min(Theme.sized(420), parent.width)
                label: "Title of the game"
                placeholderText: "Title of the game"
                value: part.cast.view.title
                enabled: !part.about.offline
                onAccepted: research.search(text)
            }

            Button {
                look: "solid"
                symbol: "search"
                text: "Search"
                enabled: title.text.trim() !== "" && research.view.busy === "" && !part.about.offline
                onClicked: research.search(title.text)
            }
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: research.view.busy !== "" ? research.view.busy : research.view.trouble
            color: research.view.trouble !== "" && research.view.busy === "" ? Theme.trouble : Theme.soft
        }

        Words {
            width: parent.width
            visible: research.view.nothing
            text: "Nobody knows a game with this title. Try a part of it or its original title, or ask a chat as described below."
        }

        Repeater {
            model: Rows {
                rows: research.view.results
            }

            Item {
                id: found

                required property int index
                required property var row

                width: parent.width
                height: Math.max(names.implicitHeight, take.height) + Theme.gap3

                Rectangle {
                    visible: found.index > 0
                    width: parent.width
                    height: 1
                    color: Theme.hair
                }

                Column {
                    id: names

                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - take.width - Theme.gap4

                    Words {
                        width: parent.width
                        text: found.row.title
                        font: Theme.strong
                    }

                    Words {
                        width: parent.width
                        text: found.row.origin
                        font: Theme.small
                        color: Theme.soft
                    }
                }

                Button {
                    id: take

                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: "This one"
                    Accessible.description: found.row.title
                    enabled: research.view.busy === ""
                    onClicked: research.take(found.row.key)
                }
            }
        }
    }

    Card {
        width: parent.width

        Heading {
            width: parent.width
            text: "Or ask a chat"
        }

        Words {
            width: parent.width
            text: "For games that no database knows. Copy the question into any chat with a language model, then paste its answer here."
        }

        Button {
            visible: research.view.question === ""
            text: "Write the question"
            enabled: title.text.trim() !== ""
            onClicked: research.question(title.text)
        }

        Column {
            width: parent.width
            visible: research.view.question !== ""
            spacing: Theme.gap3

            TextEdit {
                id: question

                width: parent.width
                text: research.view.question
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.Wrap
                font: Theme.body
                color: Theme.ink
                selectionColor: Theme.lamp
                selectedTextColor: Theme.lampInk
                Accessible.role: Accessible.StaticText
                Accessible.name: text
            }

            Button {
                id: copy

                property bool done: false

                symbol: done ? "check" : "copy"
                text: done ? "Copied" : "Copy the question"
                onClicked: {
                    question.selectAll();
                    question.copy();
                    question.deselect();
                    done = true;
                }
            }

            Writing {
                id: answer

                width: parent.width
                label: "The answer of the chat"
                placeholderText: "Paste the whole answer here"
            }

            Button {
                look: "solid"
                text: "Take over the answer"
                enabled: answer.text.trim() !== "" && research.view.busy === ""
                onClicked: research.answer(title.text, answer.text)
            }
        }
    }

    Card {
        width: parent.width

        Heading {
            width: parent.width
            text: "Pass it on"
        }

        Words {
            width: parent.width
            text: "The cast with its voices, the text box and the pronunciations fit into one small file, for a friend or for another computer. There is nothing about you in it."
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                id: save

                property bool done: false

                visible: part.cast.view.game !== ""
                symbol: done ? "check" : ""
                text: done ? "Saved" : "Save to a file…"
                onClicked: saving.open()
            }

            Button {
                text: "Take over a file…"
                onClicked: taking.open()
            }
        }
    }

    Desktop.FileDialog {
        id: saving

        objectName: "saving"
        title: "Save the cast of " + part.cast.view.title
        fileMode: Desktop.FileDialog.SaveFile
        nameFilters: ["Casts of Locutura (*.toml)"]
        defaultSuffix: "toml"
        onAccepted: part.cast.passOn(selectedFile)
    }

    Desktop.FileDialog {
        id: taking

        objectName: "taking"
        title: "Take over a cast"
        nameFilters: ["Casts of Locutura (*.toml)"]
        onAccepted: part.cast.takeOver(selectedFile)
    }

    Connections {
        target: part.cast

        function onPassedOn() {
            save.done = true;
        }
        function onViewChanged() {
            save.done = false;
        }
    }

    Button {
        visible: part.cast.view.game !== ""
        look: "quiet"
        symbol: "trash-2"
        text: "Forget this game"
        onClicked: forget.open()
    }

    Dialog {
        id: forget

        title: "Forget " + part.cast.view.title + "?"
        yes: "Forget it"
        grave: true
        onAccepted: part.cast.forgetGame()

        contentItem: Words {
            text: "Its cast, their voices, the text box and the pronunciations are deleted. That cannot be undone."
        }
    }
}
