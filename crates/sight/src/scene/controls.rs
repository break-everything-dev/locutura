//! The words on the buttons of a game: what one presses to save, to go back or to leave.

/// All in lower case and without dots. A label of several words counts if all of them are here.
const WORDS: &[&str] = &[
    // English
    "about",
    "achievements",
    "auto",
    "autosave",
    "back",
    "backlog",
    "bonus",
    "chapters",
    "close",
    "complete",
    "config",
    "continue",
    "credits",
    "delete",
    "display",
    "exit",
    "extra",
    "extras",
    "forward",
    "fullscreen",
    "gallery",
    "game",
    "help",
    "hide",
    "history",
    "language",
    "load",
    "log",
    "main",
    "menu",
    "mute",
    "new",
    "next",
    "options",
    "page",
    "pause",
    "preferences",
    "prefs",
    "previous",
    "qload",
    "qsave",
    "quick",
    "quit",
    "resume",
    "return",
    "rollback",
    "save",
    "saved",
    "saves",
    "screen",
    "screenshot",
    "select",
    "settings",
    "skip",
    "skipping",
    "slot",
    "slots",
    "sound",
    "speed",
    "start",
    "system",
    "text",
    "title",
    "ui",
    "version",
    "volume",
    "window",
    // German, French, Spanish
    "beenden",
    "einstellungen",
    "fortsetzen",
    "hilfe",
    "laden",
    "neues",
    "optionen",
    "speichern",
    "spiel",
    "starten",
    "titel",
    "überspringen",
    "verlauf",
    "weiter",
    "zurück",
    "aide",
    "charger",
    "continuer",
    "historique",
    "jouer",
    "options",
    "passer",
    "préférences",
    "quitter",
    "retour",
    "sauvegarder",
    "ajustes",
    "ayuda",
    "cargar",
    "continuar",
    "empezar",
    "guardar",
    "historial",
    "opciones",
    "preferencias",
    "saltar",
    "salir",
    "volver",
    // Japanese
    "はじめから",
    "つづきから",
    "続きから",
    "最初から",
    "オート",
    "オプション",
    "ギャラリー",
    "クイックセーブ",
    "クイックロード",
    "コンフィグ",
    "スキップ",
    "スタート",
    "セーブ",
    "タイトル",
    "バックログ",
    "メニュー",
    "ロード",
    "ログ",
    "履歴",
    "戻る",
    "終了",
    "設定",
];

/// Whether a text is nothing but the label of a button.
pub(super) fn is_control(text: &str) -> bool {
    let plain = |word: &str| -> String {
        word.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let mut words = text.split_whitespace().map(plain).filter(|word| !word.is_empty()).peekable();
    words.peek().is_some() && words.all(|word| WORDS.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_told_from_what_people_say() {
        for text in ["Q.Save", "Auto Save", "MAIN MENU", "Quick save complete.", "セーブ", "Zurück"] {
            assert!(is_control(text), "{text}");
        }
        for text in ["Go back to the house", "Save her", "The stairs", "12", "...", "CRASH"] {
            assert!(!is_control(text), "{text}");
        }
    }
}
