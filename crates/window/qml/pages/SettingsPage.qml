pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// Every setting there is. Which ones, their words and their limits come from model/settings.rs.
Page {
    id: page

    title: "Settings"

    Preferences {
        id: preferences

        Component.onCompleted: lookUp()
    }

    Repeater {
        model: Rows {
            rows: preferences.view.groups
        }

        Card {
            id: group

            required property var row

            width: Math.min(page.room, Theme.sized(820))
            spacing: Theme.gap5 - Theme.gap1

            Heading {
                width: parent.width
                text: group.row.title
            }

            Words {
                width: parent.width
                visible: text !== ""
                text: group.row.note
                color: Theme.soft
            }

            Loader {
                width: parent.width
                active: group.row.key === "internet"
                visible: active
                sourceComponent: hosts
            }

            Repeater {
                model: Rows {
                    rows: group.row.items
                }

                SettingRow {
                    width: parent.width
                    preferences: preferences
                }
            }

            Loader {
                width: parent.width
                active: group.row.key === "assistant" && (group.row.items.find(item => item.key === "assistant.kind")?.value ?? "") === "compatible"
                visible: active
                sourceComponent: secret
            }
        }
    }

    Words {
        width: page.room
        text: "Locutura " + Application.version + ", under the MIT licence. Set in Atkinson Hyperlegible Next and Grenze, with symbols from Lucide."
        font: Theme.small
        color: Theme.soft
    }

    Component {
        id: hosts

        Column {
            spacing: Theme.gap2

            Repeater {
                model: Rows {
                    rows: preferences.view.hosts
                }

                Column {
                    id: host

                    required property var row

                    width: parent.width

                    Words {
                        width: parent.width
                        text: host.row.key
                        font: Theme.strong
                    }

                    Words {
                        width: parent.width
                        text: host.row.purpose
                        font: Theme.small
                        color: Theme.soft
                    }
                }
            }
        }
    }

    Component {
        id: secret

        Column {
            spacing: Theme.gap2

            Words {
                width: parent.width
                text: "Key"
            }

            Words {
                width: parent.width
                text: preferences.view.has_key ? "A key is kept in the credential store of the system. It is never shown again." : "If the server wants one. It is kept in the credential store of the system and never in a file of ours."
                font: Theme.small
                color: Theme.soft
            }

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Field {
                    id: key

                    width: Math.min(implicitWidth, parent.width)
                    label: "Key of the assistant"
                    placeholderText: preferences.view.has_key ? "Another key" : "Key"
                    echoMode: TextInput.Password
                }

                Button {
                    text: "Keep it"
                    enabled: key.text !== ""
                    onClicked: {
                        preferences.saveKey(key.text);
                        key.clear();
                    }
                }

                Button {
                    visible: preferences.view.has_key
                    look: "quiet"
                    symbol: "trash-2"
                    text: "Forget the key"
                    onClicked: preferences.saveKey("")
                }
            }
        }
    }
}
