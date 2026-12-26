//! Structures of `model` as QML sees them.

use std::path::PathBuf;

use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QUrl, QVariant};
use serde::Serialize;
use serde_json::Value;

/// The structure as nested maps and lists, which are objects and arrays in QML. The names of the fields stay
/// as they are, so that one can search for them.
pub fn to_qml(value: &impl Serialize) -> QVariant {
    // Structures of numbers, words and lists cannot fail to serialise.
    serde_json::to_value(value).map_or_else(|_| QVariant::default(), convert)
}

/// The path of a file that a dialog has given us.
pub fn path(file: &QUrl) -> Option<PathBuf> {
    file.to_local_file().map(|path| PathBuf::from(path.to_string()))
}

fn convert(value: Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(yes) => QVariant::from(&yes),
        Value::Number(number) => QVariant::from(&number.as_f64().unwrap_or_default()),
        Value::String(words) => QVariant::from(&QString::from(&words)),
        Value::Array(items) => {
            let mut list = QList::<QVariant>::default();
            for item in items {
                list.append(convert(item));
            }
            QVariant::from(&list)
        }
        Value::Object(fields) => {
            let mut map = QMap::<QMapPair_QString_QVariant>::default();
            for (name, value) in fields {
                map.insert(QString::from(&name), convert(value));
            }
            QVariant::from(&map)
        }
    }
}
