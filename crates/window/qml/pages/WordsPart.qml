pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// How words of this game are said.
Card {
    id: part

    required property Cast cast
    readonly property real room: width - 2 * inset

    Heading {
        width: part.room
        text: "How words are said"
    }

    Words {
        width: part.room
        text: "Write a word as the game does, and beside it how it sounds: in syllables such as shih-VAWN, or in any spelling that is read right."
    }

    Flow {
        id: form

        width: part.room
        spacing: Theme.gap2

        function takeDown() {
            if (word.text.trim() === "" || sounds.text.trim() === "")
                return;
            part.cast.pronounce(word.text, sounds.text);
            word.clear();
            sounds.clear();
            word.forceActiveFocus();
        }

        Field {
            id: word

            width: Math.min(Theme.sized(200), parent.width)
            label: "The word as the game writes it"
            placeholderText: "Siobhan"
            onAccepted: sounds.forceActiveFocus()
        }

        Field {
            id: sounds

            width: Math.min(Theme.sized(200), parent.width)
            label: "How it sounds"
            placeholderText: "shih-VAWN"
            onAccepted: form.takeDown()
        }

        Button {
            symbol: "ear"
            text: "Hear"
            enabled: sounds.text.trim() !== ""
            onClicked: part.cast.hearWord(sounds.text)
        }

        Button {
            look: "solid"
            symbol: "plus"
            text: "Add"
            enabled: word.text.trim() !== "" && sounds.text.trim() !== ""
            onClicked: form.takeDown()
        }
    }

    Column {
        width: part.room

        Repeater {
            model: Rows {
                rows: part.cast.view.words
            }

            Item {
                id: entry

                required property int index
                required property var row

                width: part.room
                height: drop.height + Theme.gap3

                Rectangle {
                    width: parent.width
                    height: 1
                    color: Theme.hair
                }

                Words {
                    id: written

                    anchors.verticalCenter: parent.verticalCenter
                    width: (parent.width - hear.width - drop.width) / 2
                    text: entry.row.key
                    font: Theme.strong
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                }

                Words {
                    anchors.left: written.right
                    anchors.right: hear.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: entry.row.sounds
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                }

                IconButton {
                    id: hear

                    anchors.right: drop.left
                    anchors.verticalCenter: parent.verticalCenter
                    symbol: "ear"
                    tip: "Hear “" + entry.row.key + "”"
                    onClicked: part.cast.hearWord(entry.row.sounds)
                }

                IconButton {
                    id: drop

                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    symbol: "trash-2"
                    tip: "Read “" + entry.row.key + "” as it is written"
                    onClicked: part.cast.pronounce(entry.row.key, "")
                }
            }
        }
    }
}
