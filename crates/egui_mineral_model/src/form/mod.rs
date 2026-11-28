//! Form declarations over app-owned values, without a UI toolkit: `#[derive(Form)]` keys ([`FieldKey`]), the
//! presentation of each field ([`FieldSpec`]), its rules ([`FormModel`], [`Validator`]s), the [`Report`] of a run
//! and the meta state a UI drives ([`FormState`]). `egui_mineral::form` renders them; [`VisitFields`] walks the
//! declared fields for any other consumer.

mod input;
mod model;
mod spec;
mod state;
mod validators;
mod visit;

/// Declares a form on a struct with named fields: the keys in `T::KEYS`, one per field named as the field
/// (`T::KEYS.start_date`, keyed `start-date`), of a generated `<Type>FormKeys` struct, and the [`FormModel`],
/// [`FormKeys`] and [`VisitFields`] impls.
///
/// On the type:
/// - `check = path`: `fn(&self, &mut Validation<Self>)` run after the field rules, for cross-field rules;
///   repeatable.
/// - `messages = path`: the `messages!` module labels come from: message `<prefix>-<field>` labels a field, its
///   `.supporting` attribute is the help text.
/// - `prefix = "name"`: message prefix; default the kebab-case type name.
/// - `ids = "pattern"`, `help_ids = "pattern"`: message ids of the labels and help texts in an app string table,
///   resolved at display time by the app's [`Localizer`](crate::i18n::Localizer) ([`Label::Message`]); a missing
///   help message hides the line. Placeholders: `{type}`, `{field}` as written, `{Type}`, `{Field}` in
///   Pascal case, `{type-kebab}`, `{field-kebab}`; a field placeholder is required. `ids = "Label.{Type}.{Field}"`
///   labels `start_date` of `Signup` as `Label.Signup.StartDate`. Excludes `messages`.
/// - `crate = path`: path of `egui_mineral_model` (or `egui_mineral`, which re-exports it).
///
/// On a field:
/// - `label = expr`, `supporting = expr`: literal or message id ([`Label`]); the default label is the humanized
///   field name.
/// - `required`: blank fails ([`Blank`] types only); `check = expr`: a [`Validator`], repeatable, run in order.
/// - `on = Change | Blur | Submit`: [`ValidateOn`].
/// - `kind = Name`: widget kind, a [`kind`] marker or, given as a path (`kind = my::Stars`), an app's
///   [`FieldKind`]; default the value type's [`FieldInput::Kind`].
/// - `nested`: a nested `Form` value; `list`: a `Vec` of `Form` values, `key = path` (`fn(&Item) -> impl Hash + Debug`)
///   keys its items ([`ListKey::keyed`]).
/// - `rename = "key"`, `skip`.
/// - `show_if = path`: `fn(&Self) -> bool` ([`FieldKey::show_if`]); while `false` the field is neither shown
///   nor checked. `enabled_if = path`: `false` greys it out ([`FieldSpec::disabled`]) and skips its checks.
/// - any other `name` or `name = expr`: the [`FieldSpec`] option method of the kind, `.name(true)` or
///   `.name(expr)` (`masked`, `rows = 3`, `choices = ROLES`, `range = 0.0..=50.0`); `self` is the form value.
///
/// An id pattern takes known placeholders only:
///
/// ```compile_fail
/// #[derive(Default, egui_mineral_model::form::Form)]
/// #[form(ids = "Label.{Struct}.{Field}")]
/// struct Signup {
///     name: String,
/// }
/// ```
pub use egui_mineral_macros::Form;
pub use input::{Blank, Choices, FieldInput, FieldKind, Label, NumberOptions, TextOptions, kind};
pub use model::{FieldCheck, FieldId, FieldKey, FieldPath, FormModel, KeyName, ListKey, NestedKey, Report, Validation};
pub use spec::{FieldSpec, FormKeys};
pub use state::{
    FieldState, FormEdit, FormPass, FormState, SubmitError, ValidateOn, ValidationError, Validator, item_salt,
};
pub use validators::{MaxLength, MinLength, NumberRange, Required};
pub use visit::{VisitField, VisitFields, VisitList, VisitNested};
