import QtQuick
import Locutura

// The title of a page or of a part of it, set in the letters of an old playbill.
Text {
    color: Theme.ink
    font: Theme.heading
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
    lineHeight: 0.92
    Accessible.role: Accessible.Heading
    Accessible.name: text
}
