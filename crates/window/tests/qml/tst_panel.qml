import QtQuick

Item {
    width: 100
    height: 100

    Stage {
        name: "Panel"

        function card(): Item {
            return main.panel.contentItem;
        }

        function test_the_shortcut_shows_it_and_hides_it_without_a_trace() {
            begin("playing", true);
            compare(main.panel, null);
            reader.pressShortcut();
            tryVerify(() => main.panel !== null);
            verify(main.panel.flags & Qt.WindowDoesNotAcceptFocus, "The keyboard stays with the game.");
            verify(main.panel.flags & Qt.WindowStaysOnTopHint);
            if (Qt.platform.os === "linux")
                verify(main.panel.flags & Qt.X11BypassWindowManagerHint, "No game in full screen lies above it.");
            see("Mirelle Ashdown", card());
            reader.pressShortcut();
            tryVerify(() => main.panel === null);
        }

        function test_only_one_part_is_open_at_a_time() {
            begin("playing", true);
            main.togglePanel();
            press("Mirelle Ashdown’s voice", card());
            find("Another voice", card());
            press("When I press next", card());
            press("Finish everything", card());
            compare(lastAsked("set_on_next").on_next, "finish_all");
            compare(named("Another voice", card()), null);
        }

        function test_it_stays_where_it_was_put() {
            begin("playing", true);
            main.togglePanel();
            main.panel.x = 40;
            main.panel.y = 60;
            wait(500);
            main.togglePanel();
            tryVerify(() => main.panel === null);
            main.togglePanel();
            compare(main.panel.x, 40);
            compare(main.panel.y, 60);
        }

        function test_the_panel_makes_room_for_the_marking() {
            begin("playing", true);
            main.togglePanel();
            press("Text box…", card());
            tryVerify(() => main.marker !== null && main.panel === null);
        }

        function test_the_window_can_be_closed_and_the_reading_goes_on() {
            begin("playing", true);
            main.window.close();
            see("The reading goes on", main.window.contentItem);
            verify(main.window !== null);
            // As in every dialogue: Enter takes the button that is offered first.
            settle();
            keyClick(Qt.Key_Return);
            tryVerify(() => main.window === null || main.window.visibility === Window.Minimized);
            verify(main.shell.knowsAboutClosing());
        }
    }
}
