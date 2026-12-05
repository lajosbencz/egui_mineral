use std::{collections::HashSet, fmt, sync::Arc};

use serde::{Deserialize, Serialize};

use super::{
    Blank, FieldInput, FieldKind, FieldSpec, FieldValue, ListEdit, OptionEdit, Required, ValidationError, Validator,
};
use crate::{
    i18n::LocaleFormat,
    semantic::{KeyedSalt, Salt},
};

/// Leaf field `V` of the form value `T` shown as kind `Kd`: its key, accessors and presentation. `#[derive(Form)]`
/// generates one const per field; another derive or hand-written code builds them with [`Self::new`] and
/// [`Self::spec_with`].
///
/// Conditions and specs come in two forms: on the form value (`show_if`, `spec_with`), or on the value and the
/// form's [`FormModel::Context`] (`show_if_in_context`, `spec_in_context`).
pub struct FieldKey<T: FormModel, V: FieldValue, Kd: FieldKind<V> = <V as FieldInput>::Kind> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &V,
    get_mut: fn(&mut T) -> &mut V,
    spec: Option<Computed<T, FieldSpec<V, Kd>>>,
    visible: Option<Computed<T, bool>>,
    edit: Option<fn(V) -> T::Edit>,
}

// Value computed from the form value, or from it and the form context.
enum Computed<T: FormModel, R> {
    Value(fn(&T) -> R),
    Context(fn(&T, &T::Context) -> R),
}

impl<T: FormModel, R> Computed<T, R> {
    fn get(&self, value: &T, context: &T::Context) -> R {
        match self {
            Self::Value(f) => f(value),
            Self::Context(f) => f(value, context),
        }
    }
}

impl<T: FormModel, R> Clone for Computed<T, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: FormModel, R> Copy for Computed<T, R> {}

/// Context `C` of a nested value or list item, provided by the form context it lives in. Every context provides
/// `()`; `#[derive(FormContext)]` makes a type provide itself, and an app impl projects a part of its context.
pub trait Provide<C> {
    /// `C` in this context.
    fn provide(&self) -> &C;
}

impl<C> Provide<()> for C {
    fn provide(&self) -> &() {
        &()
    }
}

/// Field of `T` holding a nested form value `U`, validated and shown with `U`'s own fields.
pub struct NestedKey<T: FormModel, U: FormModel> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &U,
    get_mut: fn(&mut T) -> &mut U,
    provide: fn(&T::Context) -> &U::Context,
    visible: Option<Computed<T, bool>>,
    edit: Option<fn(U::Edit) -> T::Edit>,
}

/// Field of `T` holding an optional nested form value `U` (`Option<U>`): while present it is validated and shown
/// with `U`'s own fields under the key, while `None` it has none.
pub struct OptionalKey<T: FormModel, U: FormModel> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &Option<U>,
    get_mut: fn(&mut T) -> &mut Option<U>,
    provide: fn(&T::Context) -> &U::Context,
    visible: Option<Computed<T, bool>>,
    edit: Option<fn(OptionEdit<U>) -> T::Edit>,
}

/// Variant of the enum form value `E` holding a form value `P`: `#[derive(Form)]` on an enum generates one per
/// payload variant. Only the active variant is validated and shown, its fields under the variant's key.
pub struct VariantKey<E: FormModel, P: FormModel> {
    name: &'static str,
    index: usize,
    get: fn(&E) -> Option<&P>,
    get_mut: fn(&mut E) -> Option<&mut P>,
    provide: fn(&E::Context) -> &P::Context,
    visible: Option<Computed<E, bool>>,
    edit: Option<fn(P::Edit) -> E::Edit>,
}

/// Field of `T` holding a list of form values `U`. Item `i` lives under [`Self::at`]`(i)`, so the meta state of an
/// item (dirty, touched, server errors) and its widget state follow its index; [`Self::keyed`] makes them follow the
/// item when items are removed or reordered.
pub struct ListKey<T: FormModel, U: FormModel> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &Vec<U>,
    get_mut: fn(&mut T) -> &mut Vec<U>,
    provide: fn(&T::Context) -> &U::Context,
    visible: Option<Computed<T, bool>>,
    key: Option<fn(&U) -> Salt>,
    order: Option<fn(&U, &U) -> std::cmp::Ordering>,
    edit: Option<fn(ListEdit<U>) -> T::Edit>,
}

impl<T: FormModel, V: FieldValue, Kd: FieldKind<V>> FieldKey<T, V, Kd> {
    /// `name` keys the field (salt and agent key part) and labels it until [`Self::spec_with`]; `index` is its
    /// declaration order, the index [`VisitFields::visit_index`](super::VisitFields::visit_index) hands it out at.
    pub const fn new(name: &'static str, index: usize, get: fn(&T) -> &V, get_mut: fn(&mut T) -> &mut V) -> Self {
        Self {
            name,
            index,
            get,
            get_mut,
            spec: None,
            visible: None,
            edit: None,
        }
    }

    /// Typed edit of `T` carrying the field's new value, e.g. a variant of the derived `<T>Edit`; without one the
    /// field's edits show only in the form's path edits.
    #[must_use]
    pub const fn with_edit(mut self, edit: fn(V) -> T::Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    /// Typed edit of `T` for the field's new `value`; `None` without [`Self::with_edit`].
    pub fn edit(self, value: V) -> Option<T::Edit> {
        self.edit.map(|e| e(value))
    }

    /// Presentation computed from the form value, e.g. a label that depends on another field.
    #[must_use]
    pub const fn spec_with(mut self, spec: fn(&T) -> FieldSpec<V, Kd>) -> Self {
        self.spec = Some(Computed::Value(spec));
        self
    }

    /// Presentation computed from the form value and the form context.
    #[must_use]
    pub const fn spec_in_context(mut self, spec: fn(&T, &T::Context) -> FieldSpec<V, Kd>) -> Self {
        self.spec = Some(Computed::Context(spec));
        self
    }

    /// Field value in `value`.
    pub fn get(self, value: &T) -> &V {
        (self.get)(value)
    }

    /// Field value in `value`, mutably.
    pub fn get_mut(self, value: &mut T) -> &mut V {
        (self.get_mut)(value)
    }

    /// Presentation of the field, computed from `value` and the form `context`.
    pub fn spec(self, value: &T, context: &T::Context) -> FieldSpec<V, Kd> {
        self.spec
            .map_or_else(|| FieldSpec::new(self.name), |spec| spec.get(value, context))
    }

    /// Brings the field of `value` within its spec ([`FieldKind::conform`]); returns whether it changed.
    pub fn conform(self, value: &mut T, context: &T::Context) -> bool {
        let spec = self.spec(value, context);
        Kd::conform(self.get_mut(value), spec.options())
    }
}

impl<T: FormModel, U: FormModel> NestedKey<T, U> {
    /// `name` keys the field; `index` is its declaration order. The form's context provides the nested one.
    pub const fn new(name: &'static str, index: usize, get: fn(&T) -> &U, get_mut: fn(&mut T) -> &mut U) -> Self
    where
        T::Context: Provide<U::Context>,
    {
        Self {
            name,
            index,
            get,
            get_mut,
            provide: <T::Context as Provide<U::Context>>::provide,
            visible: None,
            edit: None,
        }
    }

    /// Typed edit of `T` wrapping an edit inside the nested value.
    #[must_use]
    pub const fn with_edit(mut self, edit: fn(U::Edit) -> T::Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    /// `edit` inside the nested value as an edit of `T`; `None` without [`Self::with_edit`].
    pub fn edit(self, edit: U::Edit) -> Option<T::Edit> {
        self.edit.map(|e| e(edit))
    }

    /// Context of the nested value in the form `context`.
    pub fn context(self, context: &T::Context) -> &U::Context {
        (self.provide)(context)
    }

    /// Field `key` of the nested value.
    pub fn then(self, key: impl KeyName<Owner = U>) -> FieldPath {
        FieldPath::from(self).then(key)
    }

    /// Nested value in `value`.
    pub fn get(self, value: &T) -> &U {
        (self.get)(value)
    }

    /// Nested value in `value`, mutably.
    pub fn get_mut(self, value: &mut T) -> &mut U {
        (self.get_mut)(value)
    }
}

impl<T: FormModel, U: FormModel> OptionalKey<T, U> {
    /// `name` keys the field; `index` is its declaration order. The form's context provides the nested one.
    pub const fn new(
        name: &'static str,
        index: usize,
        get: fn(&T) -> &Option<U>,
        get_mut: fn(&mut T) -> &mut Option<U>,
    ) -> Self
    where
        T::Context: Provide<U::Context>,
    {
        Self {
            name,
            index,
            get,
            get_mut,
            provide: <T::Context as Provide<U::Context>>::provide,
            visible: None,
            edit: None,
        }
    }

    /// Typed edit of `T` wrapping a change of the optional value.
    #[must_use]
    pub const fn with_edit(mut self, edit: fn(OptionEdit<U>) -> T::Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    /// Change `edit` as an edit of `T`; `None` without [`Self::with_edit`].
    pub fn edit(self, edit: OptionEdit<U>) -> Option<T::Edit> {
        self.edit.map(|e| e(edit))
    }

    /// Context of the nested value in the form `context`.
    pub fn context(self, context: &T::Context) -> &U::Context {
        (self.provide)(context)
    }

    /// Field `key` of the nested value.
    pub fn then(self, key: impl KeyName<Owner = U>) -> FieldPath {
        FieldPath::from(self).then(key)
    }

    /// Optional value in `value`.
    pub fn get(self, value: &T) -> &Option<U> {
        (self.get)(value)
    }

    /// Optional value in `value`, mutably.
    pub fn get_mut(self, value: &mut T) -> &mut Option<U> {
        (self.get_mut)(value)
    }
}

impl<E: FormModel, P: FormModel> VariantKey<E, P> {
    /// `name` keys the variant; `index` is its declaration order among the payload variants; `get` and `get_mut`
    /// are `Some` while the variant is active. The form's context provides the variant's.
    pub const fn new(
        name: &'static str,
        index: usize,
        get: fn(&E) -> Option<&P>,
        get_mut: fn(&mut E) -> Option<&mut P>,
    ) -> Self
    where
        E::Context: Provide<P::Context>,
    {
        Self {
            name,
            index,
            get,
            get_mut,
            provide: <E::Context as Provide<P::Context>>::provide,
            visible: None,
            edit: None,
        }
    }

    /// Typed edit of `E` wrapping an edit inside the variant's value.
    #[must_use]
    pub const fn with_edit(mut self, edit: fn(P::Edit) -> E::Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    /// `edit` inside the variant's value as an edit of `E`; `None` without [`Self::with_edit`].
    pub fn edit(self, edit: P::Edit) -> Option<E::Edit> {
        self.edit.map(|e| e(edit))
    }

    /// Context of the variant's value in the form `context`.
    pub fn context(self, context: &E::Context) -> &P::Context {
        (self.provide)(context)
    }

    /// Field `key` of the variant's value.
    pub fn then(self, key: impl KeyName<Owner = P>) -> FieldPath {
        FieldPath::from(self).then(key)
    }

    /// Variant value in `value`; `None` while another variant is active.
    pub fn get(self, value: &E) -> Option<&P> {
        (self.get)(value)
    }

    /// Variant value in `value`, mutably.
    pub fn get_mut(self, value: &mut E) -> Option<&mut P> {
        (self.get_mut)(value)
    }
}

impl<T: FormModel, U: FormModel> ListKey<T, U> {
    /// `name` keys the field; `index` is its declaration order. The form's context provides the items'.
    pub const fn new(
        name: &'static str,
        index: usize,
        get: fn(&T) -> &Vec<U>,
        get_mut: fn(&mut T) -> &mut Vec<U>,
    ) -> Self
    where
        T::Context: Provide<U::Context>,
    {
        Self {
            name,
            index,
            get,
            get_mut,
            provide: <T::Context as Provide<U::Context>>::provide,
            visible: None,
            key: None,
            order: None,
            edit: None,
        }
    }

    /// Shows the items in `cmp` order instead of stored order, e.g. gradient stops by position or a table by the
    /// column it sorts on (keys are values: pick one per column). Edits, [`ListEdit`] indices and item paths stay
    /// in stored order; items cannot be moved, since their place follows from `cmp`.
    #[must_use]
    pub const fn sorted_by(mut self, cmp: fn(&U, &U) -> std::cmp::Ordering) -> Self {
        self.order = Some(cmp);
        self
    }

    /// Stored indices of `items` in display order: [`Self::sorted_by`], stable, else stored order.
    pub fn display_order(self, items: &[U]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..items.len()).collect();
        if let Some(cmp) = self.order {
            order.sort_by(|a, b| match (items.get(*a), items.get(*b)) {
                (Some(a), Some(b)) => cmp(a, b),
                _ => std::cmp::Ordering::Equal,
            });
        }
        order
    }

    /// [`Self::sorted_by`] is set: items keep their places.
    pub const fn is_sorted(self) -> bool {
        self.order.is_some()
    }

    /// Typed edit of `T` wrapping a change of the list.
    #[must_use]
    pub const fn with_edit(mut self, edit: fn(ListEdit<U>) -> T::Edit) -> Self {
        self.edit = Some(edit);
        self
    }

    /// List change `edit` as an edit of `T`; `None` without [`Self::with_edit`].
    pub fn edit(self, edit: ListEdit<U>) -> Option<T::Edit> {
        self.edit.map(|e| e(edit))
    }

    /// Context of the items in the form `context`.
    pub fn context(self, context: &T::Context) -> &U::Context {
        (self.provide)(context)
    }

    /// Items keep their state by `key` (an id unique in the list, [`item_salt`](super::item_salt) of it) instead
    /// of their index; agent keys keep the index.
    #[must_use]
    pub const fn keyed(mut self, key: fn(&U) -> Salt) -> Self {
        self.key = Some(key);
        self
    }

    /// Item `index` of an unkeyed list; [`Self::item`] for a [`Self::keyed`] one.
    pub fn at(self, index: usize) -> FieldPath {
        FieldPath::from(self).at(index)
    }

    /// Path of `item` at `index` of the list.
    pub fn item(self, index: usize, item: &U) -> FieldPath {
        self.item_under(&FieldPath::from(self), index, item)
    }

    /// Path of `item` at `index` of the list at `list`: by its key when [`Self::keyed`], else by `index`.
    pub fn item_under(self, list: &FieldPath, index: usize, item: &U) -> FieldPath {
        match self.key {
            Some(key) => list.child(list.salt.child_salted(key(item), index)),
            None => list.at(index),
        }
    }

    /// List in `value`.
    pub fn get(self, value: &T) -> &Vec<U> {
        (self.get)(value)
    }

    /// List in `value`, mutably.
    pub fn get_mut(self, value: &mut T) -> &mut Vec<U> {
        (self.get_mut)(value)
    }
}

/// Path segment of a [`FieldKey`], [`NestedKey`], [`ListKey`] or [`VariantKey`]; sealed.
pub trait KeyName: sealed::Sealed + Copy {
    /// Type the field belongs to.
    type Owner: FormModel;

    /// Key text.
    fn name(self) -> &'static str;

    /// Declaration order in its type.
    fn index(self) -> usize;

    /// `show_if` condition of the key; `true` without one.
    fn is_visible(self, value: &Self::Owner, context: &<Self::Owner as FormModel>::Context) -> bool;
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! key_common {
    ($key:ident<$t:ident $(, $p:ident $(: $bound:path)?)*>) => {
        impl<$t: FormModel $(, $p $(: $bound)?)*> sealed::Sealed for $key<$t $(, $p)*> {}

        impl<$t: FormModel $(, $p $(: $bound)?)*> $key<$t $(, $p)*> {
            /// While `visible` is `false` for the form value, the field is neither shown nor checked.
            #[must_use]
            pub const fn show_if(mut self, visible: fn(&$t) -> bool) -> Self {
                self.visible = Some(Computed::Value(visible));
                self
            }

            /// [`Self::show_if`] on the form value and the form context.
            #[must_use]
            pub const fn show_if_in_context(mut self, visible: fn(&$t, &$t::Context) -> bool) -> Self {
                self.visible = Some(Computed::Context(visible));
                self
            }
        }

        impl<$t: FormModel $(, $p $(: $bound)?)*> KeyName for $key<$t $(, $p)*> {
            type Owner = $t;

            fn name(self) -> &'static str {
                self.name
            }

            fn index(self) -> usize {
                self.index
            }

            fn is_visible(self, value: &$t, context: &$t::Context) -> bool {
                self.visible.is_none_or(|v| v.get(value, context))
            }
        }

        impl<$t: FormModel $(, $p $(: $bound)?)*> Clone for $key<$t $(, $p)*> {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<$t: FormModel $(, $p $(: $bound)?)*> Copy for $key<$t $(, $p)*> {}

        impl<$t: FormModel $(, $p $(: $bound)?)*> fmt::Debug for $key<$t $(, $p)*> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple(stringify!($key)).field(&self.name).finish()
            }
        }

        impl<$t: FormModel $(, $p $(: $bound)?)*> From<$key<$t $(, $p)*>> for FieldPath {
            fn from(key: $key<$t $(, $p)*>) -> Self {
                Self::root(key.name)
            }
        }

        impl<$t: FormModel $(, $p $(: $bound)?)*> From<$key<$t $(, $p)*>> for FieldId {
            fn from(key: $key<$t $(, $p)*>) -> Self {
                FieldPath::from(key).id
            }
        }
    };
}

key_common!(FieldKey<T, V: FieldValue, Kd: FieldKind<V>>);
key_common!(NestedKey<T, U: FormModel>);
key_common!(ListKey<T, U: FormModel>);
key_common!(VariantKey<T, U: FormModel>);
key_common!(OptionalKey<T, U: FormModel>);

/// Location of a field in the form value: field keys and list indices from the root.
#[derive(Clone)]
pub struct FieldPath {
    salt: KeyedSalt,
    id: FieldId,
    // Ids of the strict prefixes, root first.
    ancestors: Arc<[FieldId]>,
}

/// Identity of a [`FieldPath`]: field state, errors and required marks are keyed by it. Keys, paths and
/// `&FieldPath` convert into it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FieldId(Salt);

impl From<&FieldPath> for FieldId {
    fn from(path: &FieldPath) -> Self {
        path.id
    }
}

impl From<FieldPath> for FieldId {
    fn from(path: FieldPath) -> Self {
        path.id
    }
}

impl FieldPath {
    fn root(name: &str) -> Self {
        let salt = KeyedSalt::from(name);
        Self {
            id: FieldId(salt.id_salt()),
            salt,
            ancestors: Arc::from([]),
        }
    }

    fn child(&self, salt: KeyedSalt) -> Self {
        let ancestors = self.ancestors.iter().copied().chain([self.id]).collect();
        Self {
            id: FieldId(salt.id_salt()),
            salt,
            ancestors,
        }
    }

    /// Path of the root field `key`.
    pub fn from_key(key: impl KeyName) -> Self {
        Self::root(key.name())
    }

    /// Path of the root field `name`, for fields named at runtime.
    pub fn named(name: &str) -> Self {
        Self::root(name)
    }

    /// Field `name` of the value at `prefix`, a root field when `None`.
    pub fn under(prefix: Option<&Self>, name: &str) -> Self {
        prefix.map_or_else(|| Self::root(name), |p| p.then_named(name))
    }

    /// Item `index` of the list at this path.
    #[must_use]
    pub fn at(&self, index: usize) -> Self {
        self.child(self.salt.child(index))
    }

    /// Field `key` of the value at this path.
    #[must_use]
    pub fn then(&self, key: impl KeyName) -> Self {
        self.then_named(key.name())
    }

    /// Field `name` of the value at this path, for fields named at runtime.
    #[must_use]
    pub fn then_named(&self, name: &str) -> Self {
        self.child(self.salt.child(name))
    }

    /// `self` is `prefix` or lies under it, e.g. a field of a wizard step's nested value.
    pub fn starts_with(&self, prefix: &Self) -> bool {
        self.id == prefix.id || self.ancestors.contains(&prefix.id)
    }

    /// Salt of the path; fields join it to the form salt.
    pub fn salt(&self) -> &KeyedSalt {
        &self.salt
    }

    /// Identity of the path.
    pub const fn id(&self) -> FieldId {
        self.id
    }
}

impl From<&Self> for FieldPath {
    fn from(path: &Self) -> Self {
        path.clone()
    }
}

impl PartialEq for FieldPath {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for FieldPath {}

impl fmt::Debug for FieldPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("FieldPath").field(&self.salt.key()).finish()
    }
}

/// Result of validating a form value: errors by field in check order, required fields and the form error.
#[derive(Clone, Debug, Default)]
pub struct Report {
    checked: Vec<FieldPath>,
    errors: Vec<(FieldPath, ValidationError)>,
    required: HashSet<FieldId>,
    form: Option<ValidationError>,
}

impl Report {
    /// No field or form error.
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty() && self.form.is_none()
    }

    /// First error of the field `field`.
    pub fn error(&self, field: impl Into<FieldId>) -> Option<&ValidationError> {
        let id = field.into();
        self.errors.iter().find(|(p, _)| p.id == id).map(|(_, e)| e)
    }

    /// Field errors in check order.
    pub fn errors(&self) -> impl Iterator<Item = (&FieldPath, &ValidationError)> {
        self.errors.iter().map(|(p, e)| (p, e))
    }

    /// First field in check order that has an error, e.g. the wizard step to show.
    pub fn first_invalid(&self) -> Option<&FieldPath> {
        self.errors.first().map(|(p, _)| p)
    }

    /// Error of the form as a whole.
    pub fn form_error(&self) -> Option<&ValidationError> {
        self.form.as_ref()
    }

    /// Field `field` was checked with [`FieldCheck::required`].
    pub fn is_required(&self, field: impl Into<FieldId>) -> bool {
        self.required.contains(&field.into())
    }

    // Fields the rules checked, in check order.
    pub(super) fn checked(&self) -> &[FieldPath] {
        &self.checked
    }

    fn check(&mut self, path: &FieldPath) {
        if !self.checked.contains(path) {
            self.checked.push(path.clone());
        }
    }

    // First error of a field wins.
    fn fail(&mut self, path: FieldPath, error: ValidationError) {
        self.check(&path);
        if self.error(&path).is_none() {
            self.errors.push((path, error));
        }
    }
}

/// Form value with its validation rules, usually from `#[derive(Form)]`; app derives and hand-written impls are
/// equal citizens: check fields through [`FieldKey`]s in [`Self::validate`] and place them in
/// [`VisitFields::visit_index`](super::VisitFields::visit_index). A form UI runs
/// [`Self::validate`] every pass over the whole value, so fields not shown (other wizard steps, closed tabs) still
/// count.
pub trait FormModel: Sized {
    /// App state the field conditions read besides the value (a role, feature flags), handed to the form
    /// with the value; `()` for none. Nested values and list items get the context this one [`Provide`]s.
    type Context;

    /// Typed edit of this value, e.g. the `<Type>Edit` enum `#[derive(Form)]` generates: one variant per field
    /// carrying its new value, nested and list fields wrapping their own edits. The form builds them where they happen
    /// through the keys' `with_edit` constructors.
    type Edit: Clone + fmt::Debug + PartialEq;

    /// Checks fields through `v`; the first error of a field wins.
    fn validate(&self, v: &mut Validation<'_, Self>);

    /// Applies `edit` to this value; returns the edit that undoes it, `None` for an edit that changes nothing (an
    /// `Action` click, an inactive enum variant, a list index out of range). `#[derive(Form)]` generates it, so an
    /// app replays the form's typed edits of a draft on its own model and keeps the inverses for undo.
    fn apply(&mut self, edit: Self::Edit) -> Option<Self::Edit>;

    /// Path of the field `edit` sets, as the form reports it with the edit: the edited field, the list or
    /// optional value itself for a change of it, the field inside for an edit of an item, nested value or variant.
    /// Keyed list items take their path from their key in `self`, the value the edit applies to (item edits keep
    /// their index, so before or after applying). For undo labels, change logs and per-field marks.
    fn edit_path(&self, edit: &Self::Edit) -> FieldPath {
        self.edit_path_under(edit, None)
    }

    /// [`Self::edit_path`] of this value at `prefix`, the root when `None`; `#[derive(Form)]` generates it.
    fn edit_path_under(&self, edit: &Self::Edit, prefix: Option<&FieldPath>) -> FieldPath;

    /// Brings every field, of nested values and list items too, within its spec ([`FieldKind::conform`]): numbers
    /// into their ranges and onto their grids, for values loaded from files or an API. Returns the edits it made,
    /// as the form reports them. Hidden fields conform too. `#[derive(Form)]` generates it; default none.
    fn conform(&mut self, _context: &Self::Context) -> Vec<Self::Edit> {
        Vec::new()
    }

    /// [`Self::validate`] outside a form: on load, in tests, server side.
    fn report(&self, locale: &dyn LocaleFormat) -> Report
    where
        Self: FormModel<Context = ()>,
    {
        self.report_with(&(), locale)
    }

    /// [`Self::report`] with the form `context`.
    fn report_with(&self, context: &Self::Context, locale: &dyn LocaleFormat) -> Report {
        let mut report = Report::default();
        self.validate(&mut Validation::new(self, context, locale, &mut report));
        report
    }
}

// No fields: content placed outside any value (`FormUi::unbound`).
impl FormModel for () {
    type Context = ();
    type Edit = ();

    fn validate(&self, _: &mut Validation<'_, Self>) {}

    fn apply(&mut self, (): ()) -> Option<()> {
        None
    }

    // No fields: the value's own path.
    fn edit_path_under(&self, (): &(), prefix: Option<&FieldPath>) -> FieldPath {
        prefix.cloned().unwrap_or_else(|| FieldPath::named(""))
    }
}

/// Collects the checks of a [`FormModel`] `T` into a [`Report`]; keys read their values from `T`.
pub struct Validation<'a, T: FormModel> {
    value: &'a T,
    context: &'a T::Context,
    locale: &'a dyn LocaleFormat,
    prefix: Option<&'a FieldPath>,
    report: &'a mut Report,
}

impl<T: FormModel> fmt::Debug for Validation<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Validation").finish_non_exhaustive()
    }
}

impl<'a, T: FormModel> Validation<'a, T> {
    /// Checks of the form value `value` in `context` into `report`, e.g. app rules run after
    /// [`FormModel::validate`].
    pub fn new(value: &'a T, context: &'a T::Context, locale: &'a dyn LocaleFormat, report: &'a mut Report) -> Self {
        Self::under(value, context, locale, None, report)
    }

    /// Form context the conditions read.
    pub fn context(&self) -> &'a T::Context {
        self.context
    }

    fn under(
        value: &'a T,
        context: &'a T::Context,
        locale: &'a dyn LocaleFormat,
        prefix: Option<&'a FieldPath>,
        report: &'a mut Report,
    ) -> Self {
        Self {
            value,
            context,
            locale,
            prefix,
            report,
        }
    }

    fn path(&self, key: impl KeyName) -> FieldPath {
        FieldPath::under(self.prefix, key.name())
    }

    /// Value under validation.
    pub fn value(&self) -> &'a T {
        self.value
    }

    /// Parses locale-formatted input in validators.
    pub fn locale(&self) -> &'a dyn LocaleFormat {
        self.locale
    }

    /// Checks of field `key`; an unchecked field still counts as part of the form, a hidden one
    /// ([`FieldKey::show_if`]) does not and skips its checks.
    pub fn field<V: FieldValue, Kd: FieldKind<V>>(&mut self, key: FieldKey<T, V, Kd>) -> FieldCheck<'_, V> {
        let path = self.path(key);
        let visible = key.is_visible(self.value, self.context);
        if visible {
            self.report.check(&path);
        }
        let value = key.get(self.value);
        FieldCheck {
            value,
            blank: Kd::is_blank(value),
            report: self.report,
            locale: self.locale,
            path,
            failed: false,
            hidden: !visible,
        }
    }

    /// Checks of the field `name` holding `value` of kind `Kd`, for fields named at runtime.
    pub fn field_named<'v, Kd: FieldKind<V>, V: FieldValue>(
        &'v mut self,
        name: &str,
        value: &'v V,
    ) -> FieldCheck<'v, V> {
        let path = FieldPath::under(self.prefix, name);
        self.report.check(&path);
        FieldCheck {
            value,
            blank: Kd::is_blank(value),
            report: self.report,
            locale: self.locale,
            path,
            failed: false,
            hidden: false,
        }
    }

    /// Error on the field `name` of this value, for fields named at runtime.
    pub fn error_named(&mut self, name: &str, error: ValidationError) {
        let path = FieldPath::under(self.prefix, name);
        self.report.fail(path, error);
    }

    /// Error on field `key`, e.g. from a cross-field rule.
    pub fn error(&mut self, key: impl KeyName<Owner = T>, error: ValidationError) {
        let path = self.path(key);
        self.report.fail(path, error);
    }

    /// Error of the form as a whole; the first one wins.
    pub fn form_error(&mut self, error: ValidationError) {
        self.report.form.get_or_insert(error);
    }

    /// Validates the nested value of `key` with its own rules, under the path of `key`.
    pub fn nested<U: FormModel>(&mut self, key: NestedKey<T, U>) {
        if !key.is_visible(self.value, self.context) {
            return;
        }
        let path = self.path(key);
        let value = key.get(self.value);
        let context = key.context(self.context);
        value.validate(&mut Validation::under(
            value,
            context,
            self.locale,
            Some(&path),
            self.report,
        ));
    }

    /// Validates the value of `key` with its own rules while present, under the path of `key`.
    pub fn optional<U: FormModel>(&mut self, key: OptionalKey<T, U>) {
        let Some(value) = key
            .get(self.value)
            .as_ref()
            .filter(|_| key.is_visible(self.value, self.context))
        else {
            return;
        };
        let path = self.path(key);
        let context = key.context(self.context);
        value.validate(&mut Validation::under(
            value,
            context,
            self.locale,
            Some(&path),
            self.report,
        ));
    }

    /// Validates the value of variant `key` with its own rules while it is active, under the path of `key`.
    pub fn variant<P: FormModel>(&mut self, key: VariantKey<T, P>) {
        let Some(value) = key.get(self.value).filter(|_| key.is_visible(self.value, self.context)) else {
            return;
        };
        let path = self.path(key);
        let context = key.context(self.context);
        value.validate(&mut Validation::under(
            value,
            context,
            self.locale,
            Some(&path),
            self.report,
        ));
    }

    /// Validates each item of list `key` with its own rules, under `key.at(index)`.
    pub fn each<U: FormModel>(&mut self, key: ListKey<T, U>) {
        if !key.is_visible(self.value, self.context) {
            return;
        }
        let path = self.path(key);
        self.report.check(&path);
        let context = key.context(self.context);
        for (i, item) in key.get(self.value).iter().enumerate() {
            let at = key.item_under(&path, i, item);
            item.validate(&mut Validation::under(
                item,
                context,
                self.locale,
                Some(&at),
                self.report,
            ));
        }
    }
}

/// Checks of one field; the first failing check sets its error. Optional blank values skip [`Self::check`].
pub struct FieldCheck<'v, V> {
    value: &'v V,
    blank: bool,
    report: &'v mut Report,
    locale: &'v dyn LocaleFormat,
    path: FieldPath,
    failed: bool,
    hidden: bool,
}

crate::opaque_debug!(FieldCheck<'_, V>);

impl<V: FieldValue> FieldCheck<'_, V> {
    /// Runs `validator` unless blank or failed already.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "validators are built inline: `.check(MinLength(3))`"
    )]
    pub fn check(&mut self, validator: impl Validator<V>) -> &mut Self {
        if !self.blank {
            self.run(&validator);
        }
        self
    }

    fn run(&mut self, validator: &dyn Validator<V>) {
        if self.failed || self.hidden {
            return;
        }
        if let Err(e) = validator.validate(self.value, self.locale) {
            self.failed = true;
            self.report.fail(self.path.clone(), e);
        }
    }
}

impl<V: Blank> FieldCheck<'_, V> {
    /// Blank fails with [`Required`]; marks the field required for its label.
    pub fn required(&mut self) -> &mut Self {
        if self.hidden {
            return self;
        }
        self.report.required.insert(self.path.id);
        self.run(&Required);
        self
    }
}
