pragma ComponentBehavior: Bound
import QtQuick
import Locutura

// Who is in the game: the people, what is known about the game itself, and how its words are said.
Page {
    id: page

    property string part: "people"

    title: cast.view.title === "" ? "Cast" : cast.view.title

    Cast {
        id: cast
    }

    Item {
        width: page.room
        height: tools.height

        Flow {
            id: tools

            width: parent.width
            spacing: Theme.gap5

            Segments {
                width: Math.min(natural, tools.width)
                label: "Part of the page"
                options: [
                    {
                        key: "people",
                        words: "Who speaks"
                    },
                    {
                        key: "about",
                        words: "About the game"
                    },
                    {
                        key: "words",
                        words: "Pronunciation"
                    }
                ]
                value: page.part
                onAsked: key => page.part = key
            }

            Choice {
                visible: cast.view.games.length > 1
                label: "Game"
                options: cast.view.games
                chosen: cast.view.game
                onAsked: key => cast.chooseGame(key)
            }
        }
    }

    Card {
        width: page.room
        visible: cast.view.game === "" && page.part !== "about"

        Heading {
            width: parent.width
            text: "Nobody yet"
        }

        Words {
            width: parent.width
            text: "As soon as a game is being read, everybody who speaks in it appears here and keeps their voice. You can also look the game up first, so that the voices fit from the first line on."
        }

        Button {
            look: "solid"
            symbol: "search"
            text: "Look a game up"
            onClicked: page.part = "about"
        }
    }

    Loader {
        id: people

        width: page.room
        active: page.part === "people" && cast.view.game !== ""
        visible: active
        sourceComponent: PeoplePart {
            cast: cast
            onWentDown: to => page.goTo(people.y + to - Theme.gap4)
        }
    }

    Loader {
        width: page.room
        active: page.part === "about"
        visible: active
        sourceComponent: AboutPart {
            cast: cast
        }
    }

    Loader {
        width: page.room
        active: page.part === "words" && cast.view.game !== ""
        visible: active
        sourceComponent: WordsPart {
            cast: cast
        }
    }
}
