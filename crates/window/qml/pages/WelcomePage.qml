pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Locutura

// The first start: the voices, the game, the text box, and the first line.
Item {
    id: page

    signal finished
    signal markingWanted

    readonly property bool narrow: width < Theme.sized(820)

    Welcome {
        id: welcome

        onFinished: page.finished()
    }

    Play {
        id: play
    }

    Now {
        id: now
    }

    Engines {
        id: engines
    }

    Rectangle {
        id: curtain

        width: page.narrow ? parent.width : Theme.sized(340)
        height: page.narrow ? steps.y + steps.height + Theme.gap4 : parent.height
        color: Theme.curtain

        Row {
            id: sign

            x: Theme.gap5
            y: Theme.gap5
            spacing: Theme.gap3

            Mark {
                height: Theme.sized(page.narrow ? 34 : 52)
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "Locutura"
                color: Theme.curtainInk
                font: Theme.titled(page.narrow ? 30 : 46)
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
        }

        Words {
            id: motto

            anchors.top: sign.bottom
            anchors.topMargin: Theme.gap3
            x: Theme.gap5
            width: parent.width - 2 * x
            visible: !page.narrow
            text: "Gives a voice to games that have none."
            color: Theme.curtainSoft
            font: Theme.large
        }

        Flow {
            id: steps

            anchors.top: page.narrow ? sign.bottom : motto.bottom
            anchors.topMargin: page.narrow ? Theme.gap3 : Theme.gap6
            width: parent.width
            leftPadding: page.narrow ? Theme.gap3 : 0

            Repeater {
                model: Rows {
                    rows: welcome.view.steps
                }

                T.AbstractButton {
                    id: step

                    required property int index
                    required property var row

                    width: page.narrow ? implicitWidth : steps.width
                    implicitWidth: line.implicitWidth + 2 * Theme.gap3
                    implicitHeight: Math.max(Theme.control, line.implicitHeight + Theme.gap4)
                    hoverEnabled: true
                    text: row.title
                    onClicked: welcome.goTo(index)
                    Accessible.role: Accessible.PageTab
                    Accessible.name: "Step " + (index + 1) + ": " + row.title
                    Accessible.description: row.done ? "Done" : ""
                    Accessible.selected: row.open

                    contentItem: Item {
                        Row {
                            id: line

                            x: page.narrow ? Theme.gap3 : Theme.gap5
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: Theme.gap3

                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: Theme.sized(28)
                                height: Theme.sized(30)
                                topLeftRadius: width / 2
                                topRightRadius: width / 2
                                color: step.row.done || step.row.open ? Theme.lamp : Theme.lampOut

                                Icon {
                                    anchors.centerIn: parent
                                    visible: step.row.done
                                    name: "check"
                                    size: Theme.sized(18)
                                    color: Theme.lampInk
                                }

                                Words {
                                    anchors.centerIn: parent
                                    visible: !step.row.done
                                    text: step.index + 1
                                    font: Theme.strong
                                    color: step.row.open ? Theme.lampInk : Theme.curtainInk
                                    Accessible.ignored: true
                                }
                            }

                            Words {
                                anchors.verticalCenter: parent.verticalCenter
                                visible: !page.narrow || step.row.open
                                text: step.row.title
                                font: step.row.open ? Theme.largeStrong : Theme.large
                                color: Theme.curtainInk
                                wrapMode: Text.NoWrap
                                Accessible.ignored: true
                            }
                        }
                    }
                    background: Rectangle {
                        color: step.hovered ? Theme.curtainOpen : "transparent"
                    }

                    FocusRing {
                        shown: step.visualFocus
                        away: -5
                        border.color: Theme.lamp
                    }
                }
            }
        }
    }

    Scroll {
        id: scroll

        anchors.left: page.narrow ? parent.left : curtain.right
        anchors.right: parent.right
        anchors.top: page.narrow ? curtain.bottom : parent.top
        anchors.bottom: foot.top

        Column {
            x: page.narrow ? Theme.gap5 : Theme.gap6
            width: Math.min(Theme.sized(720), scroll.width - 2 * x)
            topPadding: Theme.gap6
            bottomPadding: Theme.gap5
            spacing: Theme.gap4

            Heading {
                width: parent.width
                text: welcome.view.title
                font: Theme.page
            }

            Words {
                width: parent.width
                text: welcome.view.words
                font: Theme.large
            }

            Loader {
                width: parent.width
                active: welcome.view.step === "voices" && welcome.view.downloads.length > 0
                visible: active
                sourceComponent: downloads
            }

            Loader {
                width: parent.width
                active: welcome.view.step === "game"
                visible: active
                sourceComponent: targets
            }

            Loader {
                width: parent.width
                active: welcome.view.step === "box"
                visible: active
                sourceComponent: box
            }

            Loader {
                width: parent.width
                active: welcome.view.step === "listen"
                visible: active
                sourceComponent: listen
            }
        }
    }

    Rectangle {
        id: foot

        anchors.left: scroll.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: buttons.height + 2 * Theme.gap3
        color: Theme.ground

        Rectangle {
            width: parent.width
            height: 1
            color: Theme.edge
        }

        Flow {
            id: buttons

            x: page.narrow ? Theme.gap5 : Theme.gap6
            y: Theme.gap3
            width: parent.width - 2 * x
            spacing: Theme.gap3

            Button {
                look: welcome.view.done ? "solid" : "outline"
                text: welcome.view.last ? "Finish" : welcome.view.done ? "Go on" : "Leave this out"
                onClicked: welcome.next()
            }

            Button {
                look: "quiet"
                visible: !welcome.view.last
                text: "Leave out all steps"
                onClicked: welcome.finish()
            }
        }
    }

    Component {
        id: downloads

        Card {
            spacing: Theme.gap4

            Repeater {
                model: Rows {
                    rows: welcome.view.downloads
                }

                DownloadRow {
                    width: parent.width
                    buttons: false
                }
            }

            Message {
                width: parent.width
                visible: engines.view.offline
                words: "Locutura is offline, so nothing can be fetched."
                button: "Allow the internet"
                onPressed: engines.goOnline()
            }

            Button {
                visible: text !== ""
                look: "solid"
                symbol: "download"
                text: welcome.view.fetch
                enabled: !engines.view.offline
                onClicked: welcome.fetchAll()
            }
        }
    }

    Component {
        id: targets

        Column {
            spacing: Theme.gap3

            Card {
                width: parent.width

                TargetList {
                    width: parent.width
                    play: play
                }
            }

            Button {
                look: "quiet"
                symbol: "refresh-cw"
                text: "Look again"
                onClicked: play.lookAgain()
            }
        }
    }

    Component {
        id: box

        Column {
            spacing: Theme.gap3

            Row {
                visible: now.view.reading && welcome.view.done
                spacing: Theme.gap2

                Icon {
                    name: "check"
                    color: Theme.good
                }

                Words {
                    text: "The text box is marked."
                    font: Theme.strong
                    color: Theme.good
                }
            }

            Words {
                width: parent.width
                visible: !now.view.reading
                text: "First choose the game in the step before."
                color: Theme.soft
            }

            Button {
                look: welcome.view.done ? "outline" : "solid"
                symbol: "scan-text"
                text: welcome.view.done ? "Mark it again…" : "Mark the text box…"
                enabled: now.view.reading
                onClicked: page.markingWanted()
            }
        }
    }

    Component {
        id: listen

        Column {
            spacing: Theme.gap4

            StageCard {
                width: parent.width
                view: now.view
            }

            PlayControls {
                width: parent.width
                now: now
            }
        }
    }
}
