pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// All voices of an engine, for somebody who is to have one of them.
Dialog {
    id: chooser

    property string engine: ""
    property string chosen: ""

    signal asked(string voice)

    width: Math.min(Theme.sized(620), (parent?.width ?? 0) - 2 * Theme.gap5)
    no: "Done"

    contentItem: Loader {
        active: chooser.opened || chooser.visible
        sourceComponent: VoiceTable {
            engine: chooser.engine
            chosen: chooser.chosen
            choosing: true
            onAsked: voice => chooser.asked(voice)
        }
    }
}
