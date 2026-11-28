use std::{collections::HashSet, fmt, sync::Arc};

use serde::{Deserialize, Serialize};

use super::{Blank, FieldInput, FieldKind, FieldSpec, Required, ValidationError, Validator};
use crate::{
    i18n::LocaleFormat,
    semantic::{KeyedSalt, Salt},
};

/// Leaf field `V` of the form value `T` shown as kind `Kd`: its key, accessors and presentation. `#[derive(Form)]`
/// generates one const per field; another derive or hand-written code builds them with [`Self::new`] and
/// [`Self::spec_with`].
pub struct FieldKey<T, V: FieldInput, Kd: FieldKind<V> = <V as FieldInput>::Kind> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &V,
    get_mut: fn(&mut T) -> &mut V,
    spec: Option<SpecFn<T, V, Kd>>,
    visible: Option<fn(&T) -> bool>,
}

type SpecFn<T, V, Kd> = fn(&T) -> FieldSpec<V, Kd>;

/// Field of `T` holding a nested form value `U`, validated and shown with `U`'s own fields.
pub struct NestedKey<T, U> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &U,
    get_mut: fn(&mut T) -> &mut U,
    visible: Option<fn(&T) -> bool>,
}

/// Field of `T` holding a list of form values `U`. Item `i` lives under [`Self::at`]`(i)`, so the meta state of an
/// item (dirty, touched, server errors) and its widget state follow its index; [`Self::keyed`] makes them follow the
/// item when items are removed or reordered.
pub struct ListKey<T, U> {
    name: &'static str,
    index: usize,
    get: fn(&T) -> &Vec<U>,
    get_mut: fn(&mut T) -> &mut Vec<U>,
    visible: Option<fn(&T) -> bool>,
    key: Option<fn(&U) -> Salt>,
}

impl<T, V: FieldInput, Kd: FieldKind<V>> FieldKey<T, V, Kd> {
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
        }
    }

    /// Presentation computed from the form value, e.g. a label that depends on another field.
    #[must_use]
    pub const fn spec_with(mut self, spec: fn(&T) -> FieldSpec<V, Kd>) -> Self {
        self.spec = Some(spec);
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

    /// Presentation of the field, computed from `value`.
    pub fn spec(self, value: &T) -> FieldSpec<V, Kd> {
        self.spec.map_or_else(|| FieldSpec::new(self.name), |spec| spec(value))
    }
}

impl<T, U> NestedKey<T, U> {
    /// `name` keys the field; `index` is its declaration order.
    pub const fn new(name: &'static str, index: usize, get: fn(&T) -> &U, get_mut: fn(&mut T) -> &mut U) -> Self {
        Self {
            name,
            index,
            get,
            get_mut,
            visible: None,
        }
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

impl<T, U> ListKey<T, U> {
    /// `name` keys the field; `index` is its declaration order.
    pub const fn new(
        name: &'static str,
        index: usize,
        get: fn(&T) -> &Vec<U>,
        get_mut: fn(&mut T) -> &mut Vec<U>,
    ) -> Self {
        Self {
            name,
            index,
            get,
            get_mut,
            visible: None,
            key: None,
        }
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

/// Path segment of a [`FieldKey`], [`NestedKey`] or [`ListKey`]; sealed.
pub trait KeyName: sealed::Sealed + Copy {
    /// Type the field belongs to.
    type Owner;

    /// Key text.
    fn name(self) -> &'static str;

    /// Declaration order in its type.
    fn index(self) -> usize;
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! key_common {
    ($key:ident<$t:ident $(, $p:ident $(: $bound:path)?)*>) => {
        impl<$t $(, $p $(: $bound)?)*> sealed::Sealed for $key<$t $(, $p)*> {}

        impl<$t $(, $p $(: $bound)?)*> $key<$t $(, $p)*> {
            /// While `visible` is `false` for the form value, the field is neither shown nor checked.
            #[must_use]
            pub const fn show_if(mut self, visible: fn(&$t) -> bool) -> Self {
                self.visible = Some(visible);
                self
            }

            /// [`Self::show_if`] holds for `value`; `true` without it.
            pub fn is_visible(self, value: &$t) -> bool {
                self.visible.is_none_or(|v| v(value))
            }
        }

        impl<$t $(, $p $(: $bound)?)*> KeyName for $key<$t $(, $p)*> {
            type Owner = $t;

            fn name(self) -> &'static str {
                self.name
            }

            fn index(self) -> usize {
                self.index
            }
        }

        impl<$t $(, $p $(: $bound)?)*> Clone for $key<$t $(, $p)*> {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<$t $(, $p $(: $bound)?)*> Copy for $key<$t $(, $p)*> {}

        impl<$t $(, $p $(: $bound)?)*> fmt::Debug for $key<$t $(, $p)*> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple(stringify!($key)).field(&self.name).finish()
            }
        }

        impl<$t $(, $p $(: $bound)?)*> From<$key<$t $(, $p)*>> for FieldPath {
            fn from(key: $key<$t $(, $p)*>) -> Self {
                Self::root(key.name)
            }
        }

        impl<$t $(, $p $(: $bound)?)*> From<$key<$t $(, $p)*>> for FieldId {
            fn from(key: $key<$t $(, $p)*>) -> Self {
                FieldPath::from(key).id
            }
        }
    };
}

key_common!(FieldKey<T, V: FieldInput, Kd: FieldKind<V>>);
key_common!(NestedKey<T, U>);
key_common!(ListKey<T, U>);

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

    /// Path of the root field `name`, for fields named at runtime.
    pub fn named(name: &str) -> Self {
        Self::root(name)
    }

    fn under(prefix: Option<&Self>, name: &str) -> Self {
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
    /// Checks fields through `v`; the first error of a field wins.
    fn validate(&self, v: &mut Validation<'_, Self>);

    /// [`Self::validate`] outside a form: on load, in tests, server side.
    fn report(&self, locale: &dyn LocaleFormat) -> Report {
        let mut report = Report::default();
        self.validate(&mut Validation::new(self, locale, &mut report));
        report
    }
}

/// Collects the checks of a [`FormModel`] `T` into a [`Report`]; keys read their values from `T`.
pub struct Validation<'a, T> {
    value: &'a T,
    locale: &'a dyn LocaleFormat,
    prefix: Option<&'a FieldPath>,
    report: &'a mut Report,
}

crate::opaque_debug!(Validation<'_, T>);

impl<'a, T> Validation<'a, T> {
    /// Checks of the form value `value` into `report`, e.g. app rules run after [`FormModel::validate`].
    pub fn new(value: &'a T, locale: &'a dyn LocaleFormat, report: &'a mut Report) -> Self {
        Self::under(value, locale, None, report)
    }

    fn under(
        value: &'a T,
        locale: &'a dyn LocaleFormat,
        prefix: Option<&'a FieldPath>,
        report: &'a mut Report,
    ) -> Self {
        Self {
            value,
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
    pub fn field<V: FieldInput, Kd: FieldKind<V>>(&mut self, key: FieldKey<T, V, Kd>) -> FieldCheck<'_, V> {
        let path = self.path(key);
        let visible = key.is_visible(self.value);
        if visible {
            self.report.check(&path);
        }
        FieldCheck {
            value: key.get(self.value),
            report: self.report,
            locale: self.locale,
            path,
            failed: false,
            hidden: !visible,
        }
    }

    /// Checks of the field `name` holding `value`, for fields named at runtime.
    pub fn field_named<'v, V: FieldInput>(&'v mut self, name: &str, value: &'v V) -> FieldCheck<'v, V> {
        let path = FieldPath::under(self.prefix, name);
        self.report.check(&path);
        FieldCheck {
            value,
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
        if !key.is_visible(self.value) {
            return;
        }
        let path = self.path(key);
        let value = key.get(self.value);
        value.validate(&mut Validation::under(value, self.locale, Some(&path), self.report));
    }

    /// Validates each item of list `key` with its own rules, under `key.at(index)`.
    pub fn each<U: FormModel>(&mut self, key: ListKey<T, U>) {
        if !key.is_visible(self.value) {
            return;
        }
        let path = self.path(key);
        self.report.check(&path);
        for (i, item) in key.get(self.value).iter().enumerate() {
            let at = key.item_under(&path, i, item);
            item.validate(&mut Validation::under(item, self.locale, Some(&at), self.report));
        }
    }
}

/// Checks of one field; the first failing check sets its error. Optional blank values skip [`Self::check`].
pub struct FieldCheck<'v, V> {
    value: &'v V,
    report: &'v mut Report,
    locale: &'v dyn LocaleFormat,
    path: FieldPath,
    failed: bool,
    hidden: bool,
}

crate::opaque_debug!(FieldCheck<'_, V>);

impl<V: FieldInput> FieldCheck<'_, V> {
    /// Runs `validator` unless blank or failed already.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "validators are built inline: `.check(MinLength(3))`"
    )]
    pub fn check(&mut self, validator: impl Validator<V>) -> &mut Self {
        if !self.value.is_blank() {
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
