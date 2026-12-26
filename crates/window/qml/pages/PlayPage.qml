pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs as Desktop
import Locutura

// The line that is being spoken, what stands in the way, and the choice of the game. Everything that the
// panel can do is here as well, for those who work with the keyboard: the panel leaves that to the game.
Page {
    id: page

    signal markingWanted
    signal pageWanted(string page)

    title: "Play"

    Now {
        id: now
    }

    Play {
        id: play
    }

    function help(key: string) {
        if (key === "voices" || key === "files")
            pageWanted("voices");
        else if (key === "box")
            markingWanted();
        else if (key === "research")
            pageWanted("cast");
        else
            play.tryAgain();
    }

    Desktop.FileDialog {
        id: picture

        objectName: "picture"
        title: "Save a picture of the game"
        fileMode: Desktop.FileDialog.SaveFile
        nameFilters: ["Pictures (*.png)"]
        defaultSuffix: "png"
        onAccepted: play.savePicture(selectedFile)
    }

    Repeater {
        model: Rows {
            rows: play.view.obstacles.concat(play.view.advice)
        }

        Message {
            required property var row

            width: page.room
            words: row.words
            button: row.button
            onPressed: page.help(row.key)
        }
    }

    Grid {
        id: halves

        readonly property bool wide: page.room > Theme.sized(940)
        readonly property real first: wide ? Math.round((page.room - columnSpacing) * 0.6) : page.room
        readonly property real second: wide ? page.room - first - columnSpacing : page.room

        width: page.room
        columns: wide ? 2 : 1
        columnSpacing: Theme.gap5
        rowSpacing: Theme.gap5

        Column {
            width: halves.first
            spacing: Theme.gap4

            StageCard {
                width: parent.width
                lines: 4
                view: now.view
            }

            PlayControls {
                width: parent.width
                now: now
            }

            Words {
                width: parent.width
                visible: text !== ""
                text: play.view.delay
                font: Theme.small
                color: Theme.soft
            }

            Flow {
                width: parent.width
                spacing: Theme.gap2

                Button {
                    symbol: "image"
                    text: "Describe the picture"
                    enabled: now.view.reading
                    onClicked: now.describe()
                }

                Button {
                    symbol: "scan-text"
                    text: "Mark the text box…"
                    enabled: now.view.reading
                    onClicked: page.markingWanted()
                }

                Button {
                    symbol: "camera"
                    text: "Save a picture…"
                    enabled: now.view.reading
                    onClicked: picture.open()
                }
            }

            Card {
                width: parent.width

                Heading {
                    width: parent.width
                    text: "When I press next"
                }

                NextFold {
                    width: parent.width
                    now: now
                }
            }
        }

        Column {
            width: halves.second
            spacing: Theme.gap5

            Card {
                width: parent.width

                Item {
                    width: parent.width
                    height: Math.max(title.height, again.height)

                    Heading {
                        id: title

                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - again.width
                        text: "The game"
                    }

                    Button {
                        id: again

                        anchors.right: parent.right
                        look: "quiet"
                        symbol: "refresh-cw"
                        text: "Look again"
                        onClicked: play.lookAgain()
                    }
                }

                TargetList {
                    width: parent.width
                    play: play
                }
            }

            Card {
                width: parent.width
                visible: now.view.whose !== ""

                Heading {
                    width: parent.width
                    text: now.view.whose
                }

                Words {
                    width: parent.width
                    text: now.view.voice.name
                    font: Theme.strong
                }

                VoiceFold {
                    width: parent.width
                    now: now
                }
            }
        }
    }
}
