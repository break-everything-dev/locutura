import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Marking"

        function board(): Item {
            return main.marker.contentItem;
        }

        function open(scene: string) {
            begin(scene, true);
            main.mark();
            tryVerify(() => main.marker !== null);
            tryVerify(() => all(board()).some(item => item instanceof Image && item.status === Image.Ready), 5000, "The picture is there.");
            stage_parent();
        }

        // Keys go to the window that the test lives in.
        function stage_parent() {
            parent = board();
        }

        function test_it_looks_for_the_text_by_itself_and_shows_what_it_reads() {
            open("unmarked");
            see("This looks like it.", board());
            see("You came back. I had almost stopped", board());
            press("Yes, read this", board());
            const areas = lastAsked("set_areas").areas;
            verify(areas.approved);
            fuzzyCompare(areas.text.left, 0.0875, 0.001);
            tryVerify(() => main.marker === null);
            tryVerify(() => !words().includes("does not know yet where"));
        }

        function test_a_frame_in_the_wrong_place_says_so() {
            open("playing");
            const frame = find("Text box", board());
            const picture = frame.parent;
            // Drawn anew, over the sky.
            mouseDrag(picture, picture.width * 0.3, picture.height * 0.1, picture.width * 0.4, picture.height * 0.15);
            see("There is no text in this frame.", board());
        }

        function test_the_arrow_keys_move_a_frame_and_change_its_size() {
            open("playing");
            const frame = find("Text box", board());
            frame.forceActiveFocus();
            const before = [frame.x, frame.y, frame.width, frame.height];
            keyClick(Qt.Key_Up);
            tryVerify(() => frame.y < before[1] && frame.x === before[0]);
            keyClick(Qt.Key_Left, Qt.ShiftModifier);
            tryVerify(() => frame.width < before[2]);
            fuzzyCompare(frame.height, before[3], 0.01);
        }

        function test_escape_leaves_everything_as_it_was() {
            open("playing");
            keyClick(Qt.Key_Escape);
            tryVerify(() => main.marker === null);
            compare(asked("set_areas").length, 0);
        }
    }
}
