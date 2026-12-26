import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Play"

        function test_who_speaks_and_what() {
            begin("playing", true);
            see("Mirelle Ashdown");
            see("You came back.");
            compare(main.shell.view.pages[0].note, "The Lantern House");
        }

        function test_the_word_that_is_spoken_is_marked() {
            begin("playing", true);
            reader.say("tobias", "I told you I would!", 7, 10);
            see("Tobias Renn");
            const line = all(main.window.contentItem).find(item => item instanceof TextEdit);
            tryCompare(line, "selectedText", "you");
            verify(all(main.window.contentItem).some(item => item.lamps > 0 && item.lamps < item.count), "Some of the footlights are on.");
        }

        function test_quiet_and_on_again() {
            begin("playing", true);
            press("Pause");
            lastAsked("pause");
            press("Go on");
            lastAsked("resume");
            press("Say again");
            lastAsked("repeat");
        }

        function test_the_pace_counts_at_once() {
            begin("playing", true);
            const pace = find("Pace");
            pace.forceActiveFocus();
            keyClick(Qt.Key_Right);
            fuzzyCompare(lastAsked("set_pace").pace, 1.05, 0.001);
            tryVerify(() => words().includes("1.05×"));
            // Somebody else sets it, and we show it.
            reader.set("speech.pace", "1.5");
            see("1.5×");
        }

        function test_a_voice_that_does_not_fit() {
            begin("playing", true);
            press("older");
            compare(lastAsked("recast").wanted, "older");
            compare(lastAsked("recast").character, "mirelle");
            see("Alba");
        }

        function test_choosing_another_game() {
            begin("playing", true);
            see("Harbour Notes");
            const button = all(main.window.contentItem).find(item => item.text === "Read this" && item.Accessible.description === "Harbour Notes");
            click(button);
            compare(lastAsked("watch").target, 12);
            verify(!lastAsked("watch").profile, "The one that fits.");
            see("does not know yet where this game writes its text");
            press("Mark the text box…");
            tryVerify(() => main.marker !== null);
        }

        function test_what_stands_in_the_way_is_said_and_can_be_tried_again() {
            begin("playing", true);
            reader.trouble("The game is minimised.");
            see("The game is minimised.");
            press("Try again");
            compare(lastAsked("watch").target, 11);
        }

        function test_a_reader_that_crashes_is_missed_and_found_again() {
            begin("playing", true);
            reader.stop();
            // We start it again ourselves, but here there is no program next to the tests.
            see("The reader is missing");
            verify(!main.shell.view.connected);
            reader.start("playing");
            press("Try again");
            tryVerify(() => main.shell.view.connected);
            see("Mirelle Ashdown");
        }
    }
}
