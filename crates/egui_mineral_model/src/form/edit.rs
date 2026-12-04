//! Typed edits: [`ListEdit`] of list fields, [`OptionEdit`] of optional nested values and the paths of
//! [`FormEdit`]s.

use std::fmt;

use super::{FieldPath, FormEdit, FormModel};

/// Change of a list field of items `U`. Indices are as of the change, so a sequence of them replays in order.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "U: serde::Serialize, U::Edit: serde::Serialize",
    deserialize = "U: serde::Deserialize<'de>, U::Edit: serde::Deserialize<'de>"
))]
pub enum ListEdit<U: FormModel> {
    /// `item` inserted at `index`.
    Inserted {
        /// Index of the new item.
        index: usize,
        /// Inserted whole, so the edit replays without the form.
        item: U,
    },
    /// Item at `index` removed.
    Removed {
        /// Index the item had.
        index: usize,
    },
    /// Item at `from` moved to `to`.
    Moved {
        /// Index the item had.
        from: usize,
        /// Index it has now.
        to: usize,
    },
    /// Whole list replaced, e.g. by a sort or a paste.
    Replaced(Vec<U>),
    /// Edit inside the item at `index`.
    Item {
        /// Index of the item.
        index: usize,
        /// Edit inside the item ([`FormModel::Edit`] of the item type).
        edit: U::Edit,
    },
}

impl<U: FormModel> ListEdit<U> {
    /// Applies the change to `items`; returns the change that undoes it, `None` when an index is out of range or the
    /// item's own [`FormModel::apply`] declines.
    pub fn apply(self, items: &mut Vec<U>) -> Option<Self> {
        match self {
            Self::Inserted { index, item } => (index <= items.len()).then(|| {
                items.insert(index, item);
                Self::Removed { index }
            }),
            Self::Removed { index } => (index < items.len()).then(|| Self::Inserted {
                index,
                item: items.remove(index),
            }),
            Self::Moved { from, to } => (from < items.len() && to < items.len()).then(|| {
                let item = items.remove(from);
                items.insert(to, item);
                Self::Moved { from: to, to: from }
            }),
            Self::Replaced(new) => Some(Self::Replaced(std::mem::replace(items, new))),
            Self::Item { index, edit } => items.get_mut(index)?.apply(edit).map(|edit| Self::Item { index, edit }),
        }
    }
}

impl<U: FormModel + Clone> Clone for ListEdit<U> {
    fn clone(&self) -> Self {
        match self {
            Self::Inserted { index, item } => Self::Inserted {
                index: *index,
                item: item.clone(),
            },
            Self::Removed { index } => Self::Removed { index: *index },
            Self::Moved { from, to } => Self::Moved { from: *from, to: *to },
            Self::Replaced(items) => Self::Replaced(items.clone()),
            Self::Item { index, edit } => Self::Item {
                index: *index,
                edit: edit.clone(),
            },
        }
    }
}

impl<U: FormModel + fmt::Debug> fmt::Debug for ListEdit<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inserted { index, item } => f
                .debug_struct("Inserted")
                .field("index", index)
                .field("item", item)
                .finish(),
            Self::Removed { index } => f.debug_struct("Removed").field("index", index).finish(),
            Self::Moved { from, to } => f.debug_struct("Moved").field("from", from).field("to", to).finish(),
            Self::Replaced(items) => f.debug_tuple("Replaced").field(items).finish(),
            Self::Item { index, edit } => f
                .debug_struct("Item")
                .field("index", index)
                .field("edit", edit)
                .finish(),
        }
    }
}

impl<U: FormModel + PartialEq> PartialEq for ListEdit<U> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Inserted { index: a, item: x }, Self::Inserted { index: b, item: y }) => a == b && x == y,
            (Self::Removed { index: a }, Self::Removed { index: b }) => a == b,
            (Self::Moved { from: a, to: x }, Self::Moved { from: b, to: y }) => a == b && x == y,
            (Self::Replaced(a), Self::Replaced(b)) => a == b,
            (Self::Item { index: a, edit: x }, Self::Item { index: b, edit: y }) => a == b && x == y,
            _ => false,
        }
    }
}

/// Change of an optional nested value `U` (`#[form(nested)]` on `Option<U>`).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "U: serde::Serialize, U::Edit: serde::Serialize",
    deserialize = "U: serde::Deserialize<'de>, U::Edit: serde::Deserialize<'de>"
))]
pub enum OptionEdit<U: FormModel> {
    /// Value set or cleared as a whole.
    Set(Option<U>),
    /// Edit inside the present value ([`FormModel::Edit`] of `U`).
    Inner(U::Edit),
}

impl<U: FormModel> OptionEdit<U> {
    /// Applies the change to `value`; returns the change that undoes it, `None` for an [`Self::Inner`] edit while
    /// `value` is `None` or when `U`'s own [`FormModel::apply`] declines.
    pub fn apply(self, value: &mut Option<U>) -> Option<Self> {
        match self {
            Self::Set(new) => Some(Self::Set(std::mem::replace(value, new))),
            Self::Inner(edit) => value.as_mut()?.apply(edit).map(Self::Inner),
        }
    }
}

impl<U: FormModel + Clone> Clone for OptionEdit<U> {
    fn clone(&self) -> Self {
        match self {
            Self::Set(v) => Self::Set(v.clone()),
            Self::Inner(edit) => Self::Inner(edit.clone()),
        }
    }
}

impl<U: FormModel + fmt::Debug> fmt::Debug for OptionEdit<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Set(v) => f.debug_tuple("Set").field(v).finish(),
            Self::Inner(edit) => f.debug_tuple("Inner").field(edit).finish(),
        }
    }
}

impl<U: FormModel + PartialEq> PartialEq for OptionEdit<U> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Set(a), Self::Set(b)) => a == b,
            (Self::Inner(a), Self::Inner(b)) => a == b,
            _ => false,
        }
    }
}

impl FormEdit {
    /// Path the edit is on: the field, or the list for list changes.
    pub fn path(&self) -> &FieldPath {
        match self {
            Self::Field(p) | Self::Activated(p) | Self::Replaced(p) => p,
            Self::Inserted { list, .. } | Self::Removed { list, .. } | Self::Moved { list, .. } => list,
        }
    }
}
