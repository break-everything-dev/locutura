//! The reader's own end.

use locutura_protocol::{Request, dismiss_window};
use locutura_reader::{Belongings, Left};

use super::{Done, ask_person, say};
use crate::client::{Client, Trouble};

/// Ends the reader. If there is none, that is what was wanted.
pub fn quit() -> Done {
    say(if end_reader()? { "The reader has ended." } else { "The reader was not running." })
}

/// Ends the reader and says whether there was one.
fn end_reader() -> Result<bool, Trouble> {
    match Client::call() {
        Err(Trouble::NotRunning) => Ok(false),
        Err(trouble) => Err(trouble),
        Ok(mut client) => {
            client.ask(Request::Quit)?;
            // Its files are only free when it has gone.
            while client.next_news().is_ok() {}
            Ok(true)
        }
    }
}

/// Deletes everything that Locutura has stored. A window that asks for it ends by itself, after it has told the
/// player how it went.
pub fn uninstall(keep_profiles: bool, yes: bool, asked_by_window: bool) -> Done {
    let found = Belongings::find().map_err(|error| error.to_string())?;
    let mut goes: Vec<String> = found.others.iter().map(|path| path.display().to_string()).collect();
    let mut stays = vec!["the program itself: remove it the way it was installed".to_owned()];
    if let Some(profiles) = &found.profiles {
        let what =
            format!("{} (what is known about your games, and who has which voice)", profiles.display());
        if keep_profiles { stays.push(what) } else { goes.push(what) }
    }
    goes.push("the key of the assistant, if there is one in the credential store of the system".to_owned());
    say(&format!("This will be deleted and cannot be brought back:\n  {}", goes.join("\n  ")))?;
    say(&format!("This stays:\n  {}", stays.join("\n  ")))?;
    if !yes && ask_person("Delete it? Type yes.").as_deref() != Some("yes") {
        return Err("Nothing has been deleted.".into());
    }
    // It would write down where the panel is, and on Windows its folder could not be deleted.
    if !asked_by_window && !dismiss_window() {
        return Err("The window of Locutura does not close. Quit it with a right click on the icon next to the clock, \
                    and try again. Nothing has been deleted."
            .into());
    }
    end_reader()?;
    // The folder of the reader is only free once its process has ended.
    let mut result = found.delete(!keep_profiles);
    for _ in 0..20 {
        if !matches!(result, Err(Left::Files(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let left = Belongings::find().map_err(|error| error.to_string())?;
        result = left.delete(!keep_profiles);
    }
    match result {
        Ok(()) => say("Everything has been deleted. Now you can delete the folder with the program."),
        Err(Left::Files(why)) => Err(format!("Not everything could be deleted: {why}. Try again.").into()),
        Err(Left::Key(why)) => Err(format!(
            "All files have been deleted, but not the key of your assistant: {why} It is called “locutura” there, and \
             you can delete it by hand."
        )
        .into()),
    }
}
