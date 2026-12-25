import QtQuick
import Locutura

// Text on a page.
Text {
    color: Theme.ink
    font: Theme.body
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
    lineHeight: 1.08
    Accessible.role: Accessible.StaticText
    Accessible.name: text
}
