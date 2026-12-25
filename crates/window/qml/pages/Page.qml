import QtQuick
import Locutura

// A page that scrolls, with its title.
Scroll {
    id: page

    property string title: ""
    default property alias parts: parts.data
    readonly property bool narrow: width < Theme.sized(760)
    readonly property real room: parts.width

    Accessible.role: Accessible.Pane
    Accessible.name: title

    Column {
        id: parts

        x: page.narrow ? Theme.gap5 : Theme.gap6
        width: Math.min(Theme.sized(1080), page.width - x - Theme.gap5)
        topPadding: Theme.gap5
        bottomPadding: Theme.gap6
        spacing: Theme.gap4

        Heading {
            width: parent.width
            text: page.title
            font: Theme.page
        }
    }
}
