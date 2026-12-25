import QtQuick
import Locutura

// What becomes of a line when the next one comes, and who presses the key.
Column {
    id: fold

    required property Now now
    readonly property var view: now.view

    spacing: Theme.gap3

    Segments {
        width: parent.width
        label: "What becomes of a line when I press next"
        options: [
            {
                key: "stop",
                words: "Stop"
            },
            {
                key: "finish_sentence",
                words: "Finish the sentence"
            },
            {
                key: "finish_all",
                words: "Finish everything"
            }
        ]
        value: fold.view.on_next
        onAsked: key => fold.now.setOnNext(key)
    }

    Item {
        width: parent.width
        height: Math.max(press.height, words.height)

        Words {
            id: words

            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - press.width - Theme.gap3
            text: "Press next for me once a line has been spoken"
            Accessible.ignored: true
        }

        Switch {
            id: press

            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            label: words.text
            on: fold.view.press_next
            onAsked: on => fold.now.setPressNext(on)
        }
    }
}
