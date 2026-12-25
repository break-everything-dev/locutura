import QtQuick
import Locutura

// Who speaks and what they say, set like the text box of the game itself: the name plate stands on it, and
// the footlights are its lower edge.
Item {
    id: card

    // What `Now` shows.
    required property var view
    // Lines of text that there is room for. A longer line moves up as it is spoken.
    property int lines: 3
    property int inset: Theme.gap5
    property alias font: words.font

    implicitHeight: plate.height / 2 + box.height
    Accessible.role: Accessible.Grouping
    Accessible.name: view.has_line ? view.who + ": " + view.text : view.text

    Rectangle {
        id: box

        y: plate.height / 2
        width: parent.width
        height: room.height + plate.height / 2 + Theme.gap4 + Theme.gap3 + lights.height
        color: Theme.sheet
        topLeftRadius: Theme.above
        topRightRadius: Theme.above
        bottomLeftRadius: Theme.below
        bottomRightRadius: Theme.below

        Item {
            id: room

            x: card.inset
            y: plate.height / 2 + Theme.gap3
            width: parent.width - 2 * card.inset
            height: Math.ceil(words.cursorRectangle.height * card.lines)
            clip: true

            TextEdit {
                id: words

                readonly property var view_: card.view

                // How far the text has to go up for the word that is being said to be in sight, and the line
                // before it.
                function hidden(): real {
                    if (view_.to === 0 || view_.to > length)
                        return 0;
                    const wanted = positionToRectangle(view_.to).y - cursorRectangle.height;
                    return Math.max(0, Math.min(wanted, contentHeight - room.height));
                }

                width: parent.width
                y: -hidden()
                textFormat: TextEdit.PlainText
                wrapMode: TextEdit.Wrap
                readOnly: true
                activeFocusOnPress: false
                selectByMouse: false
                persistentSelection: true
                font: Theme.spoken
                color: card.view.has_line ? Theme.ink : Theme.soft
                selectionColor: Theme.lamp
                selectedTextColor: Theme.lampInk
                Accessible.ignored: true

                // The text and the word that is being said in it belong together, so they are written
                // together. (Before Qt 6.11 marking something also counts as a change of the text.)
                function follow() {
                    if (text !== card.view.text)
                        text = card.view.text;
                    select(card.view.from, card.view.to);
                }

                onView_Changed: follow()
                Component.onCompleted: follow()

                Behavior on y {
                    NumberAnimation {
                        duration: Theme.calm
                        easing.type: Easing.OutCubic
                    }
                }
            }
        }

        Footlights {
            id: lights

            anchors.bottom: parent.bottom
            width: parent.width
            lit: card.view.speaking ? card.view.said : 0
            bottomLeftRadius: Theme.below
            bottomRightRadius: Theme.below
        }
    }

    NamePlate {
        id: plate

        x: card.inset - Theme.gap2
        widest: parent.width - 2 * x
        visible: card.view.has_line
        name: card.view.has_line ? card.view.who : " "
        manner: card.view.manner
        colour: card.view.colour
    }
}
