//! A list whose rows stay the same objects while it changes.
//!
//! A page writes `Rows { rows: play.view.targets }` and gives it to a `Repeater` or a `ListView`. Every row
//! is a structure of `model` with a field `key`. If the list changes, only what differs is touched, so the
//! place on the page and the keyboard stay where they are.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant, QModelIndex,
    QString, QVariant,
};

use crate::model::diff::{Step, steps};

/// The only role: the whole row. `Qt::UserRole + 1`.
const ROW: i32 = 0x101;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);
        /// Qt's base for lists.
        #[qobject]
        type QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/core/qhash/qhash_i32_QByteArray.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/core/qlist/qlist_i32.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QVariant, rows, READ, WRITE = set_rows, NOTIFY)]
        #[qproperty(i32, count, READ, NOTIFY)]
        type Rows = super::RowsRust;

        #[cxx_override]
        fn data(self: &Rows, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &Rows) -> QHash_i32_QByteArray;

        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &Rows, parent: &QModelIndex) -> i32;

        /// Takes a list of structures with a field `key` each. It is a variant because `qmllint` knows no
        /// lists of them.
        fn set_rows(self: Pin<&mut Rows>, rows: QVariant);
    }

    // Qt's own functions for a list that changes. None of them can do harm: a mistake shows rows wrongly.
    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginInsertRows"]
        fn begin_insert_rows(self: Pin<&mut Rows>, parent: &QModelIndex, first: i32, last: i32);
        #[inherit]
        #[cxx_name = "endInsertRows"]
        fn end_insert_rows(self: Pin<&mut Rows>);
        #[inherit]
        #[cxx_name = "beginRemoveRows"]
        fn begin_remove_rows(self: Pin<&mut Rows>, parent: &QModelIndex, first: i32, last: i32);
        #[inherit]
        #[cxx_name = "endRemoveRows"]
        fn end_remove_rows(self: Pin<&mut Rows>);
        #[inherit]
        #[cxx_name = "beginMoveRows"]
        fn begin_move_rows(
            self: Pin<&mut Rows>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
            new_parent: &QModelIndex,
            before: i32,
        ) -> bool;
        #[inherit]
        #[cxx_name = "endMoveRows"]
        fn end_move_rows(self: Pin<&mut Rows>);
        #[inherit]
        fn index(self: &Rows, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut Rows>, first: &QModelIndex, last: &QModelIndex, roles: &QList_i32);
    }
}

/// The rows behind the list.
#[derive(Default)]
pub struct RowsRust {
    rows: QVariant,
    list: Vec<Row>,
    count: i32,
}

struct Row {
    key: String,
    content: QVariant,
}

impl qobject::Rows {
    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let row = usize::try_from(index.row()).ok().and_then(|row| self.list.get(row));
        row.filter(|_| role == ROW).map_or_else(QVariant::default, |row| row.content.clone())
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut names = QHash::<QHashPair_i32_QByteArray>::default();
        names.insert(ROW, QByteArray::from("row"));
        names
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        number(self.list.len())
    }

    fn set_rows(mut self: Pin<&mut Self>, rows: QVariant) {
        let mut new: Vec<Option<Row>> =
            rows.value_or_default::<QList<QVariant>>().iter().map(|row| Some(Row::from(row))).collect();
        let keys = |list: &[Row]| list.iter().map(|row| row.key.clone()).collect::<Vec<_>>();
        let new_keys: Vec<_> = new.iter().flatten().map(|row| row.key.clone()).collect();
        let nowhere = QModelIndex::default();
        for step in steps(&keys(&self.list), &new_keys) {
            match step {
                Step::Remove { at, count } => {
                    self.as_mut().begin_remove_rows(&nowhere, number(at), number(at + count - 1));
                    self.as_mut().rust_mut().list.drain(at..at + count);
                    self.as_mut().end_remove_rows();
                }
                Step::Move { from, to } => {
                    let (row, before) = (number(from), number(to));
                    self.as_mut().begin_move_rows(&nowhere, row, row, &nowhere, before);
                    let mut fields = self.as_mut().rust_mut();
                    let row = fields.list.remove(from);
                    fields.list.insert(to, row);
                    self.as_mut().end_move_rows();
                }
                Step::Insert { at } => {
                    let Some(row) = new[at].take() else { continue };
                    self.as_mut().begin_insert_rows(&nowhere, number(at), number(at));
                    self.as_mut().rust_mut().list.insert(at, row);
                    self.as_mut().end_insert_rows();
                }
            }
        }
        for (place, row) in new.into_iter().enumerate() {
            // Those that are missing here have just been put in.
            let Some(row) = row.filter(|row| row.content != self.list[place].content) else { continue };
            self.as_mut().rust_mut().list[place] = row;
            let index = self.index(number(place), 0, &nowhere);
            let mut roles = QList::<i32>::default();
            roles.append(ROW);
            self.as_mut().data_changed(&index, &index, &roles);
        }
        self.as_mut().rust_mut().rows = rows;
        self.as_mut().rows_changed();
        let count = number(self.list.len());
        if self.count != count {
            self.as_mut().rust_mut().count = count;
            self.count_changed();
        }
    }
}

/// A place in a list as Qt counts it.
fn number(place: usize) -> i32 {
    i32::try_from(place).unwrap_or(i32::MAX)
}

impl From<&QVariant> for Row {
    fn from(row: &QVariant) -> Self {
        let fields = row.value_or_default::<QMap<QMapPair_QString_QVariant>>();
        let key = fields.get_or_default(&QString::from("key")).value_or_default::<QString>().to_string();
        Self { key, content: row.clone() }
    }
}
