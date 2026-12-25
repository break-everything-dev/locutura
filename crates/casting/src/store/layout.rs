//! How the files look. They are meant for people: one line for each piece of knowledge, a paragraph for
//! each character.

use locutura_core::{Profile, Settings};
use toml_edit::{
    Array, DocumentMut, Formatted, Item, Table, Value, ser,
    visit_mut::{self, VisitMut},
};

const PROFILE: &str = "\
# A game as Locutura knows it. Everything here can be changed and passed on. The name of this file is the
# name of the profile. What it all means: docs/profiles.md in Locutura's repository.

";

const SETTINGS: &str = "\
# The settings of Locutura. What is missing here is as usual. Your own comments stay.

";

/// The text of a profile.
pub fn of_profile(profile: &Profile) -> Result<String, ser::Error> {
    let mut document = ser::to_document(profile)?;
    // The file has that name already, and two names would sooner or later contradict each other.
    document.remove("id");
    spread(&mut document, "areas");
    if let Some(cast) = document.remove("cast") {
        let cast = cast.into_array_of_tables().map_or_else(|other| other, Item::ArrayOfTables);
        document.insert("cast", cast);
    }
    Readable.visit_document_mut(&mut document);
    Ok(format!("{PROFILE}{document}"))
}

/// The text of the settings. Whatever else is in `before`, such as comments, or words that only a newer
/// version understands, stays.
pub fn of_settings(settings: &Settings, before: Option<DocumentMut>) -> Result<String, ser::Error> {
    let mut document = ser::to_document(settings)?;
    let sections: Vec<String> =
        document.iter().filter(|(_, item)| item.is_inline_table()).map(|(name, _)| name.to_owned()).collect();
    for section in sections {
        spread(&mut document, &section);
    }
    Readable.visit_document_mut(&mut document);
    match before {
        Some(mut before) => {
            // The only setting that can be absent. What is not written would otherwise stay as it was.
            let speech = before.get_mut("speech").and_then(Item::as_table_like_mut);
            if let (None, Some(speech)) = (&settings.speech.device, speech) {
                speech.remove("device");
            }
            update(&mut before, &document);
            Ok(before.to_string())
        }
        None => Ok(format!("{SETTINGS}{document}")),
    }
}

/// Gives one of the entries a heading and lines of its own.
fn spread(document: &mut DocumentMut, name: &str) {
    if let Some(entry) = document.remove(name) {
        let entry = entry.into_table().map_or_else(|other| other, Item::Table);
        document.insert(name, entry);
    }
}

/// Changes what is different and touches nothing else.
fn update(before: &mut Table, now: &Table) {
    for (name, new) in now {
        match (before.get_mut(name), new) {
            (Some(Item::Table(old)), Item::Table(new)) => update(old, new),
            (Some(Item::Value(old)), Item::Value(new)) => {
                if old.to_string().trim() != new.to_string().trim() {
                    let around = old.decor().clone();
                    *old = new.clone();
                    *old.decor_mut() = around;
                }
            }
            _ => {
                before.insert(name, new.clone());
            }
        }
    }
}

struct Readable;

impl VisitMut for Readable {
    /// Our numbers have the precision of `f32`. Written as `f64`, 0.1 would be 0.10000000149011612.
    fn visit_float_mut(&mut self, number: &mut Formatted<f64>) {
        let short = *number.value() as f32;
        if let Ok(value) = short.to_string().parse() {
            *number = Formatted::new(value);
        }
    }

    fn visit_array_mut(&mut self, array: &mut Array) {
        visit_mut::visit_array_mut(self, array);
        if array.len() > 1 && array.iter().any(Value::is_inline_table) {
            array.iter_mut().for_each(|entry| entry.decor_mut().set_prefix("\n    "));
            array.set_trailing("\n");
            array.set_trailing_comma(true);
        }
    }
}
