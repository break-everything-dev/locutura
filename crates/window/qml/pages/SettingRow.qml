pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// One setting: what it is on the left, how it stands on the right, or below where there is no room.
Item {
    id: setting

    required property Preferences preferences
    required property var row

    readonly property bool stacked: width < Theme.sized(560) || row.kind === "text" || row.kind === "choice" && row.options.length < 4
    readonly property Item control: holder.item as Item

    visible: row.applies
    implicitHeight: stacked ? names.implicitHeight + Theme.gap2 + holder.height : Math.max(names.implicitHeight, holder.height)

    Column {
        id: names

        y: setting.stacked ? 0 : Math.max(0, (setting.height - implicitHeight) / 2)
        // A switch is small enough to stand beside its words always.
        width: setting.row.kind === "switch" ? parent.width - holder.width - Theme.gap4 : setting.stacked ? parent.width : parent.width - holder.width - Theme.gap5

        Words {
            width: parent.width
            text: setting.row.title
            Accessible.ignored: true
        }

        Words {
            width: parent.width
            visible: text !== ""
            text: setting.row.note
            font: Theme.small
            color: Theme.soft
            Accessible.ignored: true
        }
    }

    Loader {
        id: holder

        readonly property var kinds: ({
                "switch": onOff,
                "slider": number,
                "choice": setting.row.options.length < 4 ? few : many,
                "text": words,
                "shortcut": shortcut
            })
        readonly property bool below: setting.stacked && setting.row.kind !== "switch"

        x: below ? 0 : parent.width - width
        y: below ? names.implicitHeight + Theme.gap2 : Math.max(0, (setting.height - height) / 2)
        sourceComponent: kinds[setting.row.kind]
    }

    Component {
        id: onOff

        Switch {
            label: setting.row.title
            note: setting.row.note
            on: setting.row.on
            onAsked: on => setting.preferences.switchTo(setting.row.key, on)
        }
    }

    Component {
        id: number

        Row {
            spacing: Theme.gap3

            Slider {
                width: Math.min(Theme.sized(240), setting.width - value.width - Theme.gap3)
                label: setting.row.title
                words: setting.row.words
                from: setting.row.from
                to: setting.row.to
                stepSize: setting.row.step
                number: setting.row.number
                onAsked: number => setting.preferences.slide(setting.row.key, number)
            }

            Words {
                id: value

                anchors.verticalCenter: parent.verticalCenter
                width: Theme.sized(96)
                horizontalAlignment: Text.AlignRight
                text: setting.row.words
                font: Theme.strong
                Accessible.ignored: true
            }
        }
    }

    Component {
        id: few

        Segments {
            width: setting.width
            label: setting.row.title
            options: setting.row.options
            value: setting.row.value
            onAsked: key => setting.preferences.write(setting.row.key, key)
        }
    }

    Component {
        id: many

        Choice {
            width: Math.min(implicitWidth, setting.width)
            label: setting.row.title
            options: setting.row.options
            chosen: setting.row.value
            onAsked: key => setting.preferences.write(setting.row.key, key)
        }
    }

    Component {
        id: words

        Field {
            width: Math.min(Theme.sized(460), setting.width)
            label: setting.row.title
            value: setting.row.value
            onSettled: words => setting.preferences.write(setting.row.key, words)
        }
    }

    Component {
        id: shortcut

        ShortcutField {
            title: setting.row.title
            value: setting.row.value
            preferences: setting.preferences
            key: setting.row.key
            widest: setting.width
        }
    }
}
