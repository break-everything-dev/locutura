import QtQuick
import Locutura

// A sheet with things that belong together. It has no title of its own; a `Heading` inside says what it is.
Rectangle {
    id: card

    default property alias parts: parts.data
    property int inset: Theme.gap5
    property alias spacing: parts.spacing

    implicitHeight: parts.implicitHeight + 2 * inset
    color: Theme.sheet
    topLeftRadius: Theme.above
    topRightRadius: Theme.above
    bottomLeftRadius: Theme.below
    bottomRightRadius: Theme.below

    Column {
        id: parts

        x: card.inset
        y: card.inset
        width: parent.width - 2 * card.inset
        spacing: Theme.gap3
    }
}
