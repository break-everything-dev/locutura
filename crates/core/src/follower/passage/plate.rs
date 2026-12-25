//! The name plate, read many times.

use crate::text::Letters;

/// What the plate says, by majority.
#[derive(Debug)]
pub(super) struct Plate {
    pub(super) name: Option<String>,
    /// Looks that have read this name, less those that have read another.
    lead: u8,
    /// Looks in a row that have shown somebody else.
    strangers: u8,
}

impl Plate {
    pub(super) fn new(name: Option<&str>) -> Self {
        Self { name: name.map(str::to_owned), lead: 1, strangers: 0 }
    }

    pub(super) fn read(&mut self, name: Option<&str>) {
        let Some(name) = name else { return };
        if self.name.as_deref() == Some(name) {
            self.lead = self.lead.saturating_add(1);
        } else if self.name.is_none() || self.lead <= 1 {
            *self = Self::new(Some(name));
        } else {
            self.lead -= 1;
        }
    }

    pub(super) fn differs(&self, name: Option<&str>) -> bool {
        let (Some(known), Some(name)) = (&self.name, name) else { return false };
        let (known, name) = (Letters::of(known), Letters::of(name));
        known.distance(&name) > known.count().max(name.count()) / 3
    }

    pub(super) fn strange(&mut self, name: Option<&str>) -> bool {
        self.strangers = if self.differs(name) { self.strangers + 1 } else { 0 };
        self.strangers >= 2
    }
}
