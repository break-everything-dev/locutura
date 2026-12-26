pragma ComponentBehavior: Bound
import QtQuick
import Locutura
import "../qml"

// Not a test: takes the pictures for `examples/photograph.rs`.
Item {
    width: 100
    height: 100

    Stage {
        id: photographer

        name: "Photos"

        function take(name: string, item: Item) {
            wait(260);
            waitForRendering(item, 100);
            const file = reader.pictures() + "/" + name + ".png";
            grabImage(item).save(file);
        }

        function wanted(name: string): bool {
            return name.includes(reader.picturesOf());
        }

        function looks(): var {
            const rows = [];
            for (const dark of [false, true]) {
                for (const size of [[960, 640, 1], [960, 640, 1.5], [1440, 900, 1], [1440, 900, 1.5]]) {
                    rows.push({
                        dark: dark,
                        width: size[0],
                        height: size[1],
                        letters: size[2],
                        tag: size[0] + "x" + size[1] + (size[2] === 1 ? "" : "-letters" + size[2] * 100) + (dark ? "-dark" : "-light")
                    });
                }
            }
            return rows;
        }

        function dress(look: var) {
            reader.set("window.theme", look.dark ? '"dark"' : '"light"');
            reader.set("window.letters", String(look.letters));
            reader.set("window.less_motion", "false");
            tryVerify(() => Theme.dark === look.dark && Math.abs(Theme.letters - look.letters) < 0.01);
            main.window.width = look.width;
            main.window.height = look.height;
            settle();
        }

        function test_pages_data() {
            return looks();
        }

        function test_pages(look) {
            begin("playing", true);
            dress(look);
            reader.say("mirelle", "You came back. I had almost stopped counting the evenings, and the lamps with them.", 28, 35);
            const shots = [["play", () => {}], ["cast", () => press("Mirelle Ashdown")], ["cast-about", () => {
                        press("About the game");
                        press("Search");
                        see("Low Tide");
                    }], ["cast-words", () => press("Pronunciation")], ["voices", () => {}], ["settings", () => {}]];
            for (const [name, prepare] of shots) {
                const page = name.split("-")[0];
                if (main.window.page !== page)
                    main.window.page = page;
                settle();
                if (!wanted(name))
                    continue;
                prepare();
                take(name + "-" + look.tag, main.window.contentItem);
                if (["cast", "cast-about", "voices", "settings"].includes(name)) {
                    const scroll = all(main.window.contentItem).find(item => item instanceof Flickable && item.contentHeight > item.height + 10);
                    if (scroll) {
                        scroll.contentY = Math.min(scroll.height * 0.85, scroll.contentHeight - scroll.height);
                        take(name + "-further-" + look.tag, main.window.contentItem);
                        scroll.contentY = scroll.contentHeight - scroll.height;
                        take(name + "-end-" + look.tag, main.window.contentItem);
                        scroll.contentY = 0;
                    }
                }
            }
        }

        function test_removal_data() {
            return looks().filter(look => look.width === 960);
        }

        function test_removal(look) {
            if (!wanted("removal"))
                return;
            begin("playing", true);
            dress(look);
            main.window.page = "settings";
            settle();
            press("Delete everything…");
            take("removal-" + look.tag, main.window.contentItem);
        }

        function test_first_start_data() {
            return looks();
        }

        function test_first_start(look) {
            if (!wanted("welcome"))
                return;
            begin("fresh", false);
            dress(look);
            take("welcome-1-" + look.tag, main.window.contentItem);
            press("Fetch 105 MB");
            see("37 MB of 92 MB");
            take("welcome-1-fetching-" + look.tag, main.window.contentItem);
            reader.fetched("eyes");
            reader.fetched("hall-voices");
            press("Go on");
            take("welcome-2-" + look.tag, main.window.contentItem);
            click(all(main.window.contentItem).find(item => item.text === "Read this"));
            press("Go on");
            take("welcome-3-" + look.tag, main.window.contentItem);
            press(named("Leave this out") ? "Leave this out" : "Go on");
            reader.say("mirelle", "You came back. I had almost stopped counting the evenings.", 9, 14);
            take("welcome-4-" + look.tag, main.window.contentItem);
        }

        function test_marking_data() {
            return looks();
        }

        function test_marking(look) {
            if (!wanted("marking"))
                return;
            begin("unmarked", true);
            dress(look);
            main.mark();
            main.marker.width = look.width;
            main.marker.height = look.height;
            see("You came back.", main.marker.contentItem);
            take("marking-" + look.tag, main.marker.contentItem);
        }

        function test_trouble_data() {
            return looks().filter(look => look.width === 960);
        }

        function test_trouble(look) {
            if (!wanted("trouble"))
                return;
            begin("unmarked", true);
            dress(look);
            reader.trouble("The game runs in exclusive full screen, which hides it from Locutura. Switch it to “borderless” or to a window.");
            see("borderless");
            take("trouble-" + look.tag, main.window.contentItem);
            main.window.close();
            wait(200);
            take("trouble-closing-" + look.tag, main.window.contentItem);
        }

        function test_panel_data() {
            return looks().filter(look => look.width === 1440);
        }

        // The panel on the game, as a player sees it. The two are windows of their own, so the game is
        // painted under a copy of the panel here.
        function test_panel(look) {
            if (!wanted("panel"))
                return;
            begin("playing", true);
            dress(look);
            main.window.width = 1600;
            main.window.height = 900;
            reader.say("mirelle", "You came back. I had almost stopped counting the evenings, and the lamps with them.", 28, 35);
            const table = scene.createObject(main.window.contentItem) as Item;
            tryVerify(() => table.ready);
            for (const open of ["", "voice", "next"]) {
                table.card.open = open;
                take("panel" + (open === "" ? "" : "-" + open) + "-" + look.tag, table);
            }
            reader.say("", "Rain drums on the harbour roofs. Somewhere below, a rope is creaking.", 0, 0);
            table.card.open = "";
            take("panel-narrator-" + look.tag, table);
            table.destroy();
            wait(20);
        }

        Component {
            id: scene

            Image {
                id: table

                readonly property alias card: card
                readonly property bool ready: status === Image.Ready

                anchors.fill: parent
                z: 100
                source: Qt.resolvedUrl("../../src/testing/scene.png")

                PanelCard {
                    id: card

                    x: parent.width - width - 24
                    y: 24
                    shell: photographer.main.shell
                    now: Now {}
                }
            }
        }

        // The marking on the game itself, where the system says where the game is.
        function test_marking_over_the_game_data() {
            return looks().filter(look => look.width === 1440 && look.letters === 1);
        }

        function test_marking_over_the_game(look) {
            if (!wanted("marking-game"))
                return;
            begin("unmarked", true);
            dress(look);
            main.window.width = 1600;
            main.window.height = 900;
            const item = over.createObject(main.window.contentItem) as Item;
            see("You came back.", item);
            take("marking-game-" + look.tag, item);
            item.destroy();
            wait(20);
        }

        Component {
            id: over

            MarkingBoard {
                anchors.fill: parent
                z: 100
                overGame: true
                marking: Marking {
                    Component.onCompleted: open(1600)
                }
            }
        }
    }
}
