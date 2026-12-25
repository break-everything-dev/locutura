//! Which windows are likely to be games.
//!
//! Nobody can know, so this only decides who stands at the top of a list from which the player
//! chooses. Points are given for what is easy to see from outside; among equals, whoever is further in
//! front comes first.

use crate::Target;

/// A window, with what the ranking wants to know about it.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// The window.
    pub target: Target,
    /// The kind of window, as the program itself calls it: its class.
    pub class: String,
    /// The file of the program with its folder, as far as it is known.
    pub path: String,
    /// Width and height of what it shows.
    pub size: (u32, u32),
    /// Whether it covers its whole screen.
    pub fills_screen: bool,
}

/// What engines call their windows. Written in small letters; the beginning is enough.
const ENGINES: [&str; 11] = [
    "unitywndclass",
    "unrealwindow",
    "sdl_app", // Ren'Py and many others
    "glfw",
    "lwjgl",
    "engine", // Godot
    "yygamemaker",
    "rgss player",    // RPG Maker
    "ttvpwindowform", // Kirikiri
    "renpy",
    "steam_app_", // what Proton calls every game
];

/// Parts of folders in which shops put games.
const GAME_FOLDERS: [&str; 5] =
    ["/steamapps/common/", "/gog games/", "/itch/apps/", "/epic games/", "/games/"];

/// Programs that are open on most computers and are not games. The beginning is enough.
const NOT_GAMES: [&str; 40] = [
    "applicationframehost",
    "chrome",
    "chromium",
    "cmd",
    "code",
    "conhost",
    "devenv",
    "discord",
    "dolphin",
    "explorer",
    "firefox",
    "gnome-",
    "kate",
    "konsole",
    "msedge",
    "ms-teams",
    "mspaint",
    "nautilus",
    "notepad",
    "obs",
    "onenote",
    "opera",
    "outlook",
    "plasma",
    "powershell",
    "pwsh",
    "shellexperiencehost",
    "slack",
    "soffice",
    "spotify",
    "steam",
    "systemsettings",
    "taskmgr",
    "telegram",
    "textinputhost",
    "thunderbird",
    "vlc",
    "windowsterminal",
    "winword",
    "xterm",
];

/// Programs of our own. Nobody wants to be read to about what is being read.
const OURS: &str = "locutura";

/// Leaves ourselves out and puts the most likely games first.
pub fn most_likely_first(mut windows: Vec<Candidate>) -> Vec<Target> {
    windows.retain(|window| {
        window.target.process != std::process::id() && !begins(&window.target.program, &[OURS])
    });
    windows.sort_by_key(|window| std::cmp::Reverse(points(window)));
    windows.into_iter().map(|window| window.target).collect()
}

fn points(window: &Candidate) -> i32 {
    let path = window.path.to_lowercase().replace('\\', "/");
    let (width, height) = window.size;
    let shape = width as f32 / height.max(1) as f32;
    let usual_shape =
        [16.0 / 9.0, 16.0 / 10.0, 4.0 / 3.0].into_iter().any(|usual: f32| (shape - usual).abs() < 0.01);
    [
        (begins(&window.class, &ENGINES), 4),
        (GAME_FOLDERS.iter().any(|folder| path.contains(folder)), 4),
        (window.fills_screen, 2),
        (usual_shape, 1),
        (begins(&window.target.program, &NOT_GAMES), -8),
    ]
    .into_iter()
    .map(|(holds, points)| if holds { points } else { 0 })
    .sum()
}

fn begins(name: &str, with: &[&str]) -> bool {
    let name = name.to_lowercase();
    with.iter().any(|beginning| name.starts_with(beginning))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(program: &str, class: &str, path: &str, size: (u32, u32)) -> Candidate {
        let target = Target { id: 1, title: program.to_owned(), program: program.to_owned(), process: 0 };
        Candidate { target, class: class.to_owned(), path: path.to_owned(), size, fills_screen: false }
    }

    fn order(windows: Vec<Candidate>) -> Vec<String> {
        most_likely_first(windows).into_iter().map(|target| target.program).collect()
    }

    #[test]
    fn games_come_before_everything_else() {
        let windows = vec![
            window(
                "firefox.exe",
                "MozillaWindowClass",
                r"C:\Program Files\Mozilla Firefox\firefox.exe",
                (1600, 900),
            ),
            window("reader.exe", "SomeClass", r"C:\Program Files\Reader\reader.exe", (900, 1000)),
            window("story.exe", "SDL_app", r"D:\Stories\story.exe", (1280, 720)),
            window("lamp.exe", "Whatever", r"D:\SteamLibrary\steamapps\common\Lamp\lamp.exe", (1280, 720)),
        ];
        assert_eq!(order(windows), ["story.exe", "lamp.exe", "reader.exe", "firefox.exe"]);
    }

    #[test]
    fn a_browser_that_fills_the_screen_is_still_not_a_game() {
        let mut browser = window("chrome.exe", "Chrome_WidgetWin_1", "", (1920, 1080));
        browser.fills_screen = true;
        assert_eq!(order(vec![browser, window("odd.exe", "Odd", "", (801, 333))]), ["odd.exe", "chrome.exe"]);
    }

    #[test]
    fn among_equals_the_one_in_front_comes_first() {
        let windows = vec![window("b", "", "", (100, 90)), window("a", "", "", (100, 90))];
        assert_eq!(order(windows), ["b", "a"]);
    }

    #[test]
    fn we_do_not_read_ourselves() {
        let mut own = window("tests", "", "", (1280, 720));
        own.target.process = std::process::id();
        let others =
            vec![own, window("locutura-window.exe", "Qt", "", (400, 300)), window("a", "", "", (1, 1))];
        assert_eq!(order(others), ["a"]);
    }
}
