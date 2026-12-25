import QtQuick
import Locutura

// A button with a symbol only. What it does stands in `tip`, which screen readers say as its name.
Button {
    id: control

    look: "quiet"
    horizontalPadding: 0
    implicitWidth: implicitHeight
    display: Button.IconOnly
    Accessible.name: tip
    Accessible.description: ""
}
