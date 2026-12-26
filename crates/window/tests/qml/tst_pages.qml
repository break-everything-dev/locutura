import QtQuick
import Locutura

Item {
    width: 100
    height: 100

    Stage {
        name: "Pages"

        function show(page: string) {
            main.window.page = page;
            settle();
        }

        // ---- the cast ----

        function test_everybody_is_there_and_says_how_we_know() {
            begin("playing", true);
            show("cast");
            see("The Lantern House");
            see("Dr. Ottoline Quill");
            press("Mirelle Ashdown");
            see("The game also writes Mira and Miss Ashdown.");
            find("Documented");
            see("the youngest lamplighter in forty years");
        }

        function test_what_the_player_says_counts() {
            begin("playing", true);
            show("cast");
            press("Casimir Vane");
            press("Old");
            const saved = lastAsked("save_profile").profile.cast.find(one => one.id === "casimir");
            compare(saved.age.value, "old");
            compare(saved.age.basis, "player");
            find("Your choice");
        }

        function test_a_voice_can_be_chosen_from_all_of_them() {
            begin("playing", true);
            show("cast");
            press("Tobias Renn");
            press("Choose…");
            const overlay = main.window.contentItem;
            tryVerify(() => all(overlay).some(item => item.text === "Take"));
            settle();
            click(all(overlay).find(item => item.text === "Take" && item.Accessible.description === "Isla"));
            const saved = lastAsked("save_profile").profile.cast.find(one => one.id === "tobias");
            compare(saved.voices[0].voice, "isla");
            verify(saved.voices[0].chosen_by_player);
        }

        function test_a_voice_says_whatever_it_is_given() {
            begin("playing", true);
            show("voices");
            find("Words to hear").text = "Mind the step.";
            click(all(main.window.contentItem).find(item => item.text === "Hear" && item.Accessible.description === "Isla"));
            const heard = lastAsked("hear");
            compare(heard.text, "Mind the step.");
            compare(heard.voice.voice, "isla");
        }

        // The program that knows how to delete everything is not there in a test, and that is what is said.
        function test_whoever_removes_locutura_is_told_how_it_went() {
            begin("playing", true);
            show("settings");
            press("Delete everything…");
            see("That cannot be undone.");
            press("Keep the profiles of my games");
            press("Cancel");
            press("Delete everything…");
            press("Delete it");
            see("Nothing has been deleted");
            find("Quit Locutura");
        }

        function test_looking_a_game_up() {
            begin("playing", true);
            show("cast");
            press("About the game");
            see("This game has no voices of its own.");
            press("Search");
            see("The Lantern House: Low Tide");
            compare(asked("research").length, 0);
            click(all(main.window.contentItem).find(item => item.text === "This one"));
            compare(lastAsked("research").key, "example:1");
        }

        function test_a_cast_is_passed_on_and_taken_over() {
            begin("playing", true);
            show("cast");
            press("About the game");
            // The dialogs belong to the system, so the tests do only what comes after them.
            const saving = findChild(main.window, "saving");
            saving.selectedFile = "file:///tmp/lantern.toml";
            saving.accepted();
            compare(lastAsked("export_profile").id, "the-lantern-house");
            verify(lastAsked("export_profile").path.endsWith("lantern.toml"));
            find("Saved");
            const taking = findChild(main.window, "taking");
            taking.selectedFile = Qt.resolvedUrl("../../src/testing/scene.png");
            taking.accepted();
            see("is not a profile of Locutura");
            taking.selectedFile = Qt.resolvedUrl("../../Cargo.toml");
            taking.accepted();
            see("A Borrowed Cast");
        }

        function test_enter_alone_deletes_nothing() {
            begin("playing", true);
            show("cast");
            press("About the game");
            press("Forget this game");
            see("Its cast, their voices");
            keyClick(Qt.Key_Return);
            tryVerify(() => !words().includes("Its cast, their voices"));
            compare(asked("delete_profile").length, 0);
            press("Forget this game");
            press("Forget it");
            compare(lastAsked("delete_profile").id, asked("profile")[0].id);
        }

        function test_a_word_is_said_differently() {
            begin("playing", true);
            show("cast");
            press("Pronunciation");
            see("mih-REL");
            const word = find("The word as the game writes it");
            word.forceActiveFocus();
            for (const letter of "Vane")
                keyClick(letter);
            keyClick(Qt.Key_Return);
            for (const letter of "vayn")
                keyClick(letter);
            keyClick(Qt.Key_Return);
            compare(lastAsked("save_profile").profile.words.length, 3);
            see("vayn");
        }

        // ---- voices ----

        function test_fetching_shows_how_far_it_is_and_can_be_stopped() {
            begin("playing", true);
            show("voices");
            see("24.8 MB from models.example.org".replace("24.8", "25"));
            compare(asked("fetch").length, 0);
            const fetch = all(main.window.contentItem).find(item => item.text === "Fetch 25 MB");
            fetch.clicked();
            compare(lastAsked("fetch").id, "chamber-voices");
            see("9.9 MB of 25 MB");
            reader.fetched("chamber-voices");
            tryVerify(() => !words().includes("9.9 MB of 25 MB"));
        }

        // ---- settings ----

        function test_a_switch_is_kept() {
            begin("playing", true);
            show("settings");
            const names = find("Say who speaks");
            names.clicked();
            compare(lastAsked("save_settings").settings.reading.names, true);
            tryVerify(() => find("Say who speaks").on);
        }

        function test_a_shortcut_is_recorded_by_pressing_it() {
            begin("playing", true);
            show("settings");
            const button = find("Skip the line: Shift+F4");
            button.forceActiveFocus();
            keyClick(Qt.Key_Space);
            keyClick(Qt.Key_F2, Qt.ShiftModifier);
            see("Shift+F2 is already used for “Pause, or go on”.");
            keyClick(Qt.Key_F9, Qt.ShiftModifier);
            find("Skip the line: Shift+F9");
            compare(lastAsked("save_settings").settings.shortcuts.skip, "Shift+F9");
        }

        function test_dark_and_light() {
            begin("playing", true);
            const before = String(main.window.color);
            reader.set("window.theme", '"dark"');
            tryVerify(() => String(main.window.color) !== before);
        }

        // ---- the first start ----

        function test_the_first_start_leads_to_the_first_line() {
            begin("fresh", false);
            see("Fetch the voices");
            see("models.example.org");
            compare(asked("fetch").length, 0);
            press("Fetch 105 MB");
            compare(asked("fetch").length, 2);
            reader.fetched("eyes");
            reader.fetched("hall-voices");
            see("The voices are here.");
            press("Go on");
            see("The Lantern House");
            click(all(main.window.contentItem).find(item => item.text === "Read this"));
            tryVerify(() => named("Go on") !== null);
            press("Go on");
            see("Mark the text box");
            press("Leave this out");
            press("Finish");
            tryVerify(() => !main.window.welcoming);
            see("The game");
        }

        function test_whoever_comes_back_finds_the_games_and_no_complaint() {
            begin("playing", false);
            press("Leave out all steps");
            leave();
            const before = asked("targets").length;
            launch();
            verify(!main.window.welcoming);
            tryVerify(() => asked("targets").length > before, 3000, "The list of games is filled.");
            settle();
            verify(!complained());
        }

        // ---- for everybody ----

        function test_everything_that_the_keyboard_reaches_has_a_name_data() {
            return ["play", "cast", "voices", "settings"].map(page => ({
                        tag: page
                    }));
        }

        function test_everything_that_the_keyboard_reaches_has_a_name(data) {
            begin("playing", true);
            show(data.tag);
            const nameless = all(main.window.contentItem).filter(item => item.activeFocusOnTab && item.enabled && item.Accessible.name === "");
            compare(nameless.map(item => String(item)), []);
        }

        function test_symbols_come_out_of_the_compiler_as_they_went_in() {
            begin("playing", true);
            const symbols = all(main.window.contentItem).filter(item => item instanceof Icon);
            verify(symbols.length > 5);
            compare(symbols.filter(item => item.text.length !== 1).map(item => item.name), []);
        }

        function test_nothing_is_cut_off_with_large_letters_data() {
            const rows = [];
            for (const page of ["play", "cast", "voices", "settings"]) {
                for (const letters of [1, 1.5, 2]) {
                    rows.push({
                        tag: page + ", " + letters * 100 + " %",
                        page: page,
                        letters: letters
                    });
                }
            }
            return rows;
        }

        function test_nothing_is_cut_off_with_large_letters(data) {
            begin("playing", true);
            main.window.width = 960;
            main.window.height = 640;
            reader.set("window.letters", String(data.letters));
            show(data.page);
            const right = main.window.width;
            const outside = all(main.window.contentItem).filter(item => item instanceof Text && item.text !== "" && item.mapToItem(main.window.contentItem, Math.min(item.width, item.contentWidth), 0).x > right + 1);
            compare(outside.map(item => item.text), []);
            const narrow = all(main.window.contentItem).filter(item => item instanceof Words && item.elide === Text.ElideNone && item.contentWidth > item.width + 1 && item.parent?.clip !== true);
            compare(narrow.map(item => item.text), []);
        }
    }
}
