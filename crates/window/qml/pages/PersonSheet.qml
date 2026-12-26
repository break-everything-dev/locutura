pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// Everything about somebody: their voice, what is known about them, and how we know.
Card {
    id: sheet

    required property Cast cast
    required property var person
    readonly property var choices: cast.choices()
    readonly property real room: width - 2 * inset

    spacing: Theme.gap4

    NamePlate {
        widest: sheet.room
        name: sheet.person?.name ?? ""
        colour: sheet.person?.colour ?? -1
        font: Theme.titled(30)
    }

    Words {
        width: sheet.room
        visible: text !== ""
        text: sheet.person?.also ?? ""
        color: Theme.soft
    }

    // ---- the voice ----

    Words {
        width: sheet.room
        text: sheet.person?.voice.summary ?? ""
        font: Theme.large
    }

    Flow {
        width: sheet.room
        spacing: Theme.gap2

        Button {
            look: "solid"
            symbol: "ear"
            text: "Hear it"
            enabled: sheet.person?.voice.here ?? false
            onClicked: sheet.cast.hear(sheet.person.key)
        }

        Button {
            symbol: "refresh-cw"
            text: "Another voice"
            onClicked: sheet.cast.recast("another")
        }

        Button {
            symbol: "audio-lines"
            text: "Choose…"
            tip: "Shows all voices"
            enabled: (sheet.person?.engine ?? "") !== ""
            onClicked: chooser.open()
        }
    }

    component Setting: Item {
        id: setting

        required property string title
        property string note: ""
        property alias control: holder.data

        width: sheet.room
        implicitHeight: Math.max(names.implicitHeight, holder.childrenRect.height)

        Column {
            id: names

            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - holder.width - Theme.gap4

            Words {
                width: parent.width
                text: setting.title
                Accessible.ignored: true
            }

            Words {
                width: parent.width
                visible: text !== ""
                text: setting.note
                font: Theme.small
                color: Theme.soft
                Accessible.ignored: true
            }
        }

        Item {
            id: holder

            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: childrenRect.width
            height: childrenRect.height
        }
    }

    Setting {
        visible: sheet.person?.voice.here ?? false
        title: "Keep this voice"
        note: "Nothing that becomes known later changes it."
        control: Switch {
            label: "Keep this voice"
            on: sheet.person?.voice.kept ?? false
            onAsked: on => sheet.cast.keep(on)
        }
    }

    Setting {
        visible: sheet.person?.voice.here ?? false
        title: "Pitch"
        note: sheet.person?.voice.shift_words ?? ""
        control: Slider {
            implicitWidth: Math.min(Theme.sized(220), sheet.room * 0.55)
            label: "Pitch"
            words: sheet.person?.voice.shift_words ?? ""
            from: -3
            to: 3
            stepSize: 0.5
            number: sheet.person?.voice.shift ?? 0
            onAsked: number => sheet.cast.setShift(number)
        }
    }

    Setting {
        visible: sheet.person?.voice.here ?? false
        title: "Pace"
        note: sheet.person?.voice.pace_words ?? ""
        control: Slider {
            implicitWidth: Math.min(Theme.sized(220), sheet.room * 0.55)
            label: "Pace"
            words: sheet.person?.voice.pace_words ?? ""
            from: 0.75
            to: 1.25
            stepSize: 0.05
            number: sheet.person?.voice.pace ?? 1
            onAsked: number => sheet.cast.setPace(number)
        }
    }

    Rectangle {
        width: sheet.room
        height: 1
        color: Theme.hair
    }

    // ---- the narrator ----

    Column {
        width: sheet.room
        visible: sheet.person?.narrator ?? false
        spacing: Theme.gap2

        Words {
            width: parent.width
            text: "Who tells the story?"
            font: Theme.strong
        }

        Words {
            width: parent.width
            text: "If it is one of the characters, the narration is read in their voice."
            color: Theme.soft
        }

        Choice {
            width: Math.min(implicitWidth, parent.width)
            label: "Who tells the story"
            options: sheet.person?.tellers ?? []
            chosen: sheet.person?.told_by ?? ""
            onAsked: key => sheet.cast.setToldBy(key)
        }
    }

    // ---- everybody else ----

    component FactHead: Item {
        id: head

        required property string title
        required property var fact

        width: sheet.room
        implicitHeight: words.implicitHeight + (reason.visible ? reason.implicitHeight : 0)

        Words {
            id: words

            text: head.title
            font: Theme.strong
        }

        Origin {
            anchors.right: parent.right
            anchors.verticalCenter: words.verticalCenter
            basis: head.fact?.basis ?? "unknown"
            words: head.fact?.origin ?? ""
        }

        Words {
            id: reason

            anchors.top: words.bottom
            width: parent.width
            visible: text !== "" && head.fact?.basis !== "player"
            text: head.fact?.why ?? ""
            font: Theme.small
            color: Theme.soft
        }
    }

    Column {
        width: sheet.room
        visible: !(sheet.person?.narrator ?? true)
        spacing: Theme.gap2

        FactHead {
            title: "Sounds like"
            fact: sheet.person?.gender
        }

        Segments {
            width: parent.width
            label: "Sounds like"
            options: sheet.choices.genders
            value: sheet.person?.gender.key ?? ""
            onAsked: key => sheet.cast.setGender(key)
        }
    }

    Column {
        width: sheet.room
        visible: !(sheet.person?.narrator ?? true)
        spacing: Theme.gap2

        FactHead {
            title: "Age"
            fact: sheet.person?.age
        }

        Segments {
            width: parent.width
            label: "Age"
            options: sheet.choices.ages
            value: sheet.person?.age.key ?? ""
            onAsked: key => sheet.cast.setAge(key)
        }
    }

    Column {
        width: sheet.room
        visible: !(sheet.person?.narrator ?? true)
        spacing: Theme.gap2

        Words {
            width: parent.width
            text: "Way of speaking"
            font: Theme.strong
        }

        Repeater {
            model: Rows {
                rows: sheet.person?.manner ?? []
            }

            Item {
                id: manner

                required property var row

                width: sheet.room
                height: Math.max(drop.height, words.implicitHeight)

                Words {
                    id: words

                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - origin.width - drop.width - Theme.gap3
                    text: manner.row.words
                }

                Origin {
                    id: origin

                    anchors.right: drop.left
                    anchors.verticalCenter: parent.verticalCenter
                    basis: manner.row.basis
                    words: manner.row.origin
                    why: manner.row.why
                }

                IconButton {
                    id: drop

                    anchors.right: parent.right
                    symbol: "x"
                    tip: "Take away “" + manner.row.words + "”"
                    onClicked: sheet.cast.removeManner(manner.row.key)
                }
            }
        }

        Field {
            width: parent.width
            label: "One more word on the way of speaking"
            placeholderText: "Add a word, such as “calm”"
            onAccepted: {
                sheet.cast.addManner(text);
                clear();
            }
        }
    }

    Column {
        width: sheet.room
        visible: !(sheet.person?.narrator ?? true)
        spacing: Theme.gap2

        Words {
            width: parent.width
            text: "Other names in the game"
            font: Theme.strong
        }

        Field {
            width: parent.width
            label: "Other names in the game"
            placeholderText: "Mum, Dr. Ade"
            value: sheet.person?.aliases ?? ""
            onSettled: words => sheet.cast.setAliases(words)
        }

        Words {
            width: parent.width
            text: "With commas between them. Lines under these names get the same voice."
            font: Theme.small
            color: Theme.soft
        }
    }

    Button {
        visible: !(sheet.person?.narrator ?? true)
        look: "quiet"
        symbol: "trash-2"
        text: "Not in this game"
        onClicked: gone.open()
    }

    Dialog {
        id: gone

        title: "Take " + (sheet.person?.name ?? "") + " out?"
        yes: "Take out"
        grave: true
        onAccepted: sheet.cast.remove()

        contentItem: Words {
            text: "Their voice and everything known about them is forgotten. If the game shows the name again, they come back as somebody new."
        }
    }

    VoiceChooser {
        id: chooser

        engine: sheet.person?.engine ?? ""
        chosen: sheet.person?.voice_key ?? ""
        title: "A voice for " + (sheet.person?.name ?? "")
        onAsked: voice => sheet.cast.chooseVoice(engine, voice)
    }
}
