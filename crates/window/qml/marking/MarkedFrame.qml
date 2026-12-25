pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// One of the two frames, with its name on it. The mouse moves it and pulls its edges, and so do the arrow
// keys, with Shift for the edges.
Item {
    id: marked

    required property string which
    required property string title
    required property string help
    // The frame in fractions of the picture, and whether there is one.
    required property var frame
    required property bool active
    required property Item picture
    required property url source
    property color paint: Theme.lamp
    property color ink: Theme.lampInk
    // Where the title stands. The two frames have theirs at different ends, because one often lies on the other.
    property bool titleAtEnd: false

    signal chosen
    signal moved(real across, real down)
    signal stretched(int edgeX, int edgeY, real across, real down)
    signal done

    // A step of the arrow keys: about a line of text in four.
    readonly property real step: 0.006

    visible: frame.here
    x: frame.x * picture.width
    y: frame.y * picture.height
    width: frame.width * picture.width
    height: frame.height * picture.height
    z: active ? 1 : 0
    activeFocusOnTab: true
    onActiveFocusChanged: if (activeFocus)
        chosen()
    Accessible.role: Accessible.Graphic
    Accessible.name: title
    Accessible.description: help
    Accessible.focusable: true

    Keys.onPressed: event => {
        const ways = {
            [Qt.Key_Left]: [-1, 0],
            [Qt.Key_Right]: [1, 0],
            [Qt.Key_Up]: [0, -1],
            [Qt.Key_Down]: [0, 1]
        };
        const way = ways[event.key];
        if (!way)
            return;
        const step = event.modifiers & Qt.AltModifier ? marked.step / 6 : marked.step;
        if (event.modifiers & Qt.ShiftModifier)
            marked.stretched(Math.abs(way[0]), Math.abs(way[1]), way[0] * step, way[1] * step);
        else
            marked.moved(way[0] * step, way[1] * step);
        settled.restart();
        event.accepted = true;
    }

    Timer {
        id: settled

        interval: 350
        onTriggered: marked.done()
    }

    // The picture as it is, while all around it is dimmed.
    Item {
        anchors.fill: parent
        clip: true

        Image {
            x: -marked.x
            y: -marked.y
            width: marked.picture.width
            height: marked.picture.height
            source: marked.source
            smooth: true
        }
    }

    // Two lines, so that the frame is seen on light pictures as well as on dark ones.
    Rectangle {
        anchors.fill: parent
        anchors.margins: -5
        color: "transparent"
        border.width: 2
        border.color: Theme.curtain
    }
    Rectangle {
        anchors.fill: parent
        anchors.margins: -3
        color: "transparent"
        border.width: 3
        border.color: marked.paint
    }

    MouseArea {
        property point from

        anchors.fill: parent
        cursorShape: Qt.SizeAllCursor
        onPressed: mouse => {
            from = Qt.point(mouse.x, mouse.y);
            marked.chosen();
        }
        // The frame moves along, so what the mouse has gone is measured in the frame itself.
        onPositionChanged: mouse => marked.moved((mouse.x - from.x) / marked.picture.width, (mouse.y - from.y) / marked.picture.height)
        onReleased: marked.done()
    }

    Rectangle {
        id: tab

        anchors.bottom: parent.top
        anchors.bottomMargin: 3
        x: marked.titleAtEnd ? marked.width + 3 - width : -3
        width: label.implicitWidth + 2 * Theme.gap3
        height: label.implicitHeight + Theme.gap1
        topLeftRadius: Theme.above
        topRightRadius: Theme.above
        color: marked.paint

        Words {
            id: label

            anchors.centerIn: parent
            text: marked.title
            font: Theme.strong
            color: marked.ink
            Accessible.ignored: true
        }
    }

    Repeater {
        model: marked.active ? [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]] : []

        Rectangle {
            id: grip

            required property var modelData
            readonly property int across: modelData[0]
            readonly property int down: modelData[1]
            // Corners always, edges only where there is room between the corners.
            readonly property bool fits: (across !== 0 || marked.width > 70) && (down !== 0 || marked.height > 70)

            visible: fits
            x: (across + 1) / 2 * marked.width - width / 2
            y: (down + 1) / 2 * marked.height - height / 2
            width: 16
            height: 16
            radius: 3
            color: marked.paint
            border.width: 2
            border.color: Theme.curtain

            MouseArea {
                property point from

                anchors.fill: parent
                // Larger than it looks: hands are not always steady.
                anchors.margins: -8
                cursorShape: grip.across * grip.down > 0 ? Qt.SizeFDiagCursor : grip.across * grip.down < 0 ? Qt.SizeBDiagCursor : grip.across !== 0 ? Qt.SizeHorCursor : Qt.SizeVerCursor
                onPressed: mouse => from = Qt.point(mouse.x, mouse.y)
                onPositionChanged: mouse => marked.stretched(grip.across, grip.down, (mouse.x - from.x) / marked.picture.width, (mouse.y - from.y) / marked.picture.height)
                onReleased: marked.done()
            }
        }
    }

    FocusRing {
        shown: marked.activeFocus
        away: 6
        radius: 2
        topLeftRadius: 2
        topRightRadius: 2
        bottomLeftRadius: 2
        bottomRightRadius: 2
    }
}
