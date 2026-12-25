pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// What a player needs while the game runs: quiet, once more, onwards, and how fast and how loud.
Column {
    id: controls

    required property Now now
    readonly property var view: now.view

    spacing: Theme.gap3

    Row {
        id: row

        readonly property real share: (width - 2 * spacing) / 3

        width: parent.width
        spacing: Theme.gap2

        Button {
            width: row.share
            height: Theme.sized(52)
            horizontalPadding: Theme.gap1
            look: "solid"
            symbol: controls.view.paused ? "play" : "pause"
            text: controls.view.paused ? "Go on" : "Pause"
            enabled: controls.view.reading
            onClicked: controls.view.paused ? controls.now.resume() : controls.now.pause()
        }

        Button {
            width: row.share
            height: Theme.sized(52)
            horizontalPadding: Theme.gap1
            symbol: "rotate-ccw"
            text: "Say again"
            enabled: controls.view.has_line
            onClicked: controls.now.sayAgain()
        }

        Button {
            width: row.share
            height: Theme.sized(52)
            horizontalPadding: Theme.gap1
            symbol: "skip-forward"
            text: "Skip"
            enabled: controls.view.speaking
            onClicked: controls.now.skip()
        }
    }

    component Dial: Item {
        id: dial

        required property string symbol
        required property string title
        property alias slider: slider
        property alias words: slider.words

        width: controls.width
        implicitHeight: slider.implicitHeight

        Icon {
            id: sign

            anchors.verticalCenter: parent.verticalCenter
            name: dial.symbol
        }

        Words {
            id: title

            anchors.left: sign.right
            anchors.leftMargin: Theme.gap2
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.sized(64)
            text: dial.title
            Accessible.ignored: true
        }

        Slider {
            id: slider

            anchors.left: title.right
            anchors.right: value.left
            anchors.verticalCenter: parent.verticalCenter
            label: dial.title
        }

        Words {
            id: value

            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.sized(62)
            horizontalAlignment: Text.AlignRight
            text: slider.words
            font: Theme.strong
            Accessible.ignored: true
        }
    }

    Dial {
        symbol: "gauge"
        title: "Pace"
        words: controls.view.pace_words
        slider.from: 0.5
        slider.to: 3
        slider.stepSize: 0.05
        slider.number: controls.view.pace
        slider.onAsked: number => controls.now.setPace(number)
    }

    Dial {
        symbol: "volume-2"
        title: "Volume"
        words: controls.view.volume_words
        slider.from: 0
        slider.to: 1
        slider.stepSize: 0.05
        slider.number: controls.view.volume
        slider.onAsked: number => controls.now.setVolume(number)
    }
}
