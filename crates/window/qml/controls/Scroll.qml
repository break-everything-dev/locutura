import QtQuick
import QtQuick.Templates as T
import Locutura

// A part of the window that scrolls: with the wheel, the bar and the keyboard. Whatever the keyboard
// reaches is brought into view. The content is one item; it gets the width of the page.
Flickable {
    id: scroll

    default property alias content: holder.data

    contentWidth: width
    contentHeight: holder.childrenRect.y + holder.childrenRect.height
    boundsBehavior: Flickable.StopAtBounds
    // The mouse presses and marks things; it does not push the page.
    interactive: false
    clip: true

    function goTo(top: real) {
        contentY = Math.max(0, Math.min(top, contentHeight - height));
    }

    function reveal(item: Item) {
        const top = item.mapToItem(holder, 0, 0).y - Theme.gap5;
        const bottom = top + item.height + 2 * Theme.gap5;
        if (top < contentY)
            goTo(top);
        else if (bottom > contentY + height)
            goTo(Math.min(top, bottom - height));
    }

    // The page may have become shorter.
    onContentHeightChanged: if (contentY > 0)
        goTo(contentY)

    Item {
        id: holder

        width: scroll.width
        height: childrenRect.y + childrenRect.height
    }

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            const pixels = event.pixelDelta.y || event.angleDelta.y / 120 * Theme.sized(90);
            scroll.goTo(scroll.contentY - pixels);
        }
    }

    T.ScrollBar.vertical: ScrollBar {}

    Connections {
        target: scroll.Window.window

        function onActiveFocusItemChanged() {
            for (let item = scroll.Window.activeFocusItem; item; item = item.parent) {
                if (item === holder)
                    return scroll.reveal(scroll.Window.activeFocusItem);
            }
        }
    }

    Keys.onPressed: event => {
        const goals = {
            [Qt.Key_PageDown]: contentY + height * 0.9,
            [Qt.Key_PageUp]: contentY - height * 0.9,
            [Qt.Key_Home]: 0,
            [Qt.Key_End]: contentHeight
        };
        if (event.key in goals) {
            goTo(goals[event.key]);
            event.accepted = true;
        }
    }
}
