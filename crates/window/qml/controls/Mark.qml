import QtQuick
import Locutura

// Our sign: a caret on the edge of a stage, and the light that comes out of it when somebody speaks. While
// nobody does, there is only the caret.
Item {
    id: mark

    property bool speaking: true
    property color ink: Theme.curtainInk
    property color light: Theme.lamp

    // It is drawn on the grid of assets/locutura.svg, where it is 21 wide and 20 high.
    readonly property real unit: height / 20

    implicitHeight: Theme.sized(28)
    width: 21 * unit
    Accessible.ignored: true

    Rectangle {
        x: 3 * mark.unit
        width: 3 * mark.unit
        height: parent.height
        color: mark.ink
    }
    Rectangle {
        width: 9 * mark.unit
        height: 3 * mark.unit
        color: mark.ink
    }
    Rectangle {
        y: 16 * mark.unit
        width: parent.width
        height: 4 * mark.unit
        color: mark.ink
    }

    // A quarter of a circle, seen through a square.
    Item {
        x: 8 * mark.unit
        y: 3.5 * mark.unit
        width: 10.5 * mark.unit
        height: width
        clip: true

        Rectangle {
            property real reach: mark.speaking ? parent.width : 0

            x: -reach
            y: parent.height - reach
            width: 2 * reach
            height: width
            radius: reach
            color: mark.light

            Behavior on reach {
                NumberAnimation {
                    duration: Theme.calm
                    easing.type: Easing.OutCubic
                }
            }
        }
    }
}
