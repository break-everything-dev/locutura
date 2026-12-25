pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// Four quick ways to say what is wrong with a voice.
Column {
    id: wrong

    signal asked(string wanted)

    spacing: Theme.gap2

    Words {
        width: parent.width
        text: "Sounds wrong? It should be"
        font: Theme.strong
    }

    Flow {
        width: parent.width
        spacing: Theme.gap2

        Repeater {
            model: [
                {
                    key: "woman",
                    words: "a woman"
                },
                {
                    key: "man",
                    words: "a man"
                },
                {
                    key: "younger",
                    words: "younger"
                },
                {
                    key: "older",
                    words: "older"
                }
            ]

            Button {
                required property var modelData

                horizontalPadding: Theme.sized(14)
                text: modelData.words
                font: Theme.body
                onClicked: wrong.asked(modelData.key)
            }
        }
    }
}
