//! Typed edits from the [`FormEdit`]s of a pass; `#[derive(Form)]` builds [`FormModel::decode`] from these.

use super::{FieldPath, FormEdit, FormModel, KeyName, ListKey, NestedKey, VariantKey};

/// Change of a list field, with `E` the item's typed edit ([`FormModel::Edit`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListEdit<E> {
    /// Item inserted at `index`.
    Inserted {
        /// Index of the new item.
        index: usize,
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
    /// Whole list replaced, e.g. by [`FormEdit::Replaced`].
    Replaced,
    /// Edit inside the item at `index`.
    Item {
        /// Index of the item after this pass's list changes.
        index: usize,
        /// Edit inside the item ([`FormModel::Edit`] of the item type).
        edit: E,
    },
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

fn path_of(at: Option<&FieldPath>, key: impl KeyName) -> FieldPath {
    at.map_or_else(|| FieldPath::named(key.name()), |p| p.then(key))
}

/// `edit` changes or clicks the field `key` of the value at `at` (`None`: the form root).
pub fn decode_field(edit: &FormEdit, at: Option<&FieldPath>, key: impl KeyName) -> bool {
    matches!(edit, FormEdit::Field(p) | FormEdit::Activated(p) | FormEdit::Replaced(p) if *p == path_of(at, key))
}

/// Edit of the nested value `key` of `value` at `at`.
pub fn decode_nested<T: FormModel, U: FormModel>(
    edit: &FormEdit,
    at: Option<&FieldPath>,
    key: NestedKey<T, U>,
    value: &T,
) -> Option<U::Edit> {
    let path = path_of(at, key);
    let on = edit.path();
    (on.starts_with(&path) && *on != path)
        .then(|| key.get(value).decode(edit, Some(&path)))
        .flatten()
}

/// Edit of the active variant `key` of `value` at `at`.
pub fn decode_variant<E: FormModel, P: FormModel>(
    edit: &FormEdit,
    at: Option<&FieldPath>,
    key: VariantKey<E, P>,
    value: &E,
) -> Option<P::Edit> {
    let path = path_of(at, key);
    let on = edit.path();
    if !on.starts_with(&path) || *on == path {
        return None;
    }
    key.get(value).and_then(|p| p.decode(edit, Some(&path)))
}

/// Edit of the list `key` of `value` at `at`: a list change, or an edit inside one of its items.
pub fn decode_list<T: FormModel, U: FormModel>(
    edit: &FormEdit,
    at: Option<&FieldPath>,
    key: ListKey<T, U>,
    value: &T,
) -> Option<ListEdit<U::Edit>> {
    let path = path_of(at, key);
    match edit {
        FormEdit::Inserted { list, index } if *list == path => return Some(ListEdit::Inserted { index: *index }),
        FormEdit::Removed { list, index } if *list == path => return Some(ListEdit::Removed { index: *index }),
        FormEdit::Moved { list, from, to } if *list == path => {
            return Some(ListEdit::Moved { from: *from, to: *to });
        }
        FormEdit::Replaced(list) if *list == path => return Some(ListEdit::Replaced),
        _ => {}
    }
    let on = edit.path();
    if !on.starts_with(&path) || *on == path {
        return None;
    }
    key.get(value).iter().enumerate().find_map(|(index, item)| {
        let at = key.item_under(&path, index, item);
        on.starts_with(&at)
            .then(|| item.decode(edit, Some(&at)))
            .flatten()
            .map(|edit| ListEdit::Item { index, edit })
    })
}
