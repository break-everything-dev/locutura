import QtQuick
import Locutura

// What to do, what is read in the frames, and the button that ends it all well.
FocusScope {
    id: card

    required property Marking marking
    readonly property var view: marking.view
    readonly property var preview: view.preview
    // Where there is little room, the picture needs it more than the words do.
    property bool brief: false

    signal cancelled
    signal pictureWanted

    // Side by side if there is room, one above the other if there is not.
    readonly property bool wide: width > Theme.sized(720)

    implicitHeight: parts.height + 2 * Theme.gap4

    Rectangle {
        anchors.fill: parent
        color: Theme.sheet
        topLeftRadius: Theme.above
        topRightRadius: Theme.above
        bottomLeftRadius: Theme.below
        bottomRightRadius: Theme.below
        border.width: 3
        border.color: Theme.curtain
    }

    Column {
        id: parts

        x: Theme.gap5
        y: Theme.gap4
        width: parent.width - 2 * Theme.gap5
        spacing: Theme.gap3

        Grid {
            id: halves

            readonly property real share: card.wide ? (width - columnSpacing) / 2 : width

            width: parent.width
            columns: card.wide ? 2 : 1
            columnSpacing: Theme.gap6
            rowSpacing: Theme.gap2

            Column {
                width: halves.share
                spacing: Theme.gap2

                Heading {
                    width: parent.width
                    text: card.view.question
                }

                Words {
                    width: parent.width
                    text: card.view.trouble !== "" ? card.view.trouble : card.view.searching ? "Looking for the text box…" : card.view.advice
                    color: card.view.trouble !== "" ? Theme.trouble : Theme.ink
                }

                Words {
                    width: parent.width
                    visible: !card.brief
                    text: "With the keyboard: Tab goes to a frame, the arrow keys move it, and with Shift they change its size."
                    font: Theme.small
                    color: Theme.soft
                }
            }

            Rectangle {
                width: halves.share
                height: read.implicitHeight + 2 * Theme.gap3
                color: Theme.well
                radius: Theme.below
                Accessible.role: Accessible.StaticText
                Accessible.name: read.spoken

                Column {
                    id: read

                    readonly property bool good: card.preview.text !== ""
                    readonly property string line: card.brief && card.preview.name !== "" ? card.preview.name + ": " + card.preview.text : card.preview.text
                    readonly property string spoken: good ? "What is read there: " + (card.preview.name === "" ? "" : card.preview.name + ": ") + card.preview.text + ". " + card.preview.words : verdict.text

                    x: Theme.gap3
                    y: Theme.gap3
                    width: parent.width - 2 * x
                    spacing: Theme.gap1

                    Words {
                        width: parent.width
                        visible: !card.brief
                        text: "What is read there"
                        font: Theme.small
                        color: Theme.soft
                        Accessible.ignored: true
                    }

                    Words {
                        width: parent.width
                        visible: !card.brief && text !== ""
                        text: card.preview.name
                        font: Theme.name
                        Accessible.ignored: true
                    }

                    Words {
                        width: parent.width
                        visible: read.good
                        text: read.line
                        maximumLineCount: card.brief ? 2 : 3
                        elide: Text.ElideRight
                        Accessible.ignored: true
                    }

                    Words {
                        id: verdict

                        width: parent.width
                        visible: !card.brief || !read.good
                        text: card.preview.words === "" ? "Nothing yet: there is no frame." : card.preview.words
                        font: Theme.small
                        color: Theme.soft
                        Accessible.ignored: true
                    }
                }
            }
        }

        Flow {
            width: parent.width
            spacing: Theme.gap2

            Button {
                look: "solid"
                symbol: "check"
                text: "Yes, read this"
                enabled: card.view.can_accept
                focus: true
                onClicked: card.marking.accept()
            }

            Button {
                symbol: "scan-search"
                text: "Find by itself"
                enabled: !card.view.searching
                onClicked: card.marking.find()
            }

            Button {
                symbol: "camera"
                text: "New picture"
                tip: "Takes another picture of the game, for instance once a line can be seen"
                onClicked: card.pictureWanted()
            }

            Button {
                symbol: card.view.name.here ? "x" : "plus"
                text: card.view.name.here ? "Without the name" : card.view.text.here ? "Frame the name" : "Place a frame"
                tip: card.view.name.here ? "For games that show no names" : "Puts a frame there that the arrow keys can move"
                onClicked: card.view.name.here ? card.marking.withoutName() : card.marking.choose(card.view.text.here ? "name" : "text", true)
            }

            Button {
                look: "quiet"
                text: "Cancel"
                onClicked: card.cancelled()
            }
        }
    }
}
