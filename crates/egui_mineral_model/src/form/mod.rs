//! Form declarations over app-owned values, without a UI toolkit: `#[derive(Form)]` keys ([`FieldKey`]), the
//! presentation of each field ([`FieldSpec`]), its rules ([`FormModel`], [`Validator`]s), the [`Report`] of a run
//! and the meta state a UI drives ([`FormState`]). `egui_mineral::form` renders them; [`VisitFields`] walks the
//! declared fields for any other consumer.

mod edit;
mod input;
mod model;
mod spec;
mod state;
mod validators;
mod visit;

pub use edit::{ListEdit, OptionEdit};
/// Declares a form on a struct with named fields: the keys in `T::KEYS`, one per field named as the field
/// (`T::KEYS.start_date`, keyed `start-date`), of a generated `<Type>FormKeys` struct, and the [`FormModel`],
/// [`FormKeys`] and [`VisitFields`] impls. [`FormModel::Edit`] is a generated `<Type>Edit` enum, one variant per
/// field named as the field in Pascal case: a leaf carries its new value (an [`Action`] field is a unit), `nested`
/// the nested value's edit (an [`OptionEdit`] for an `Option`), `list` a [`ListEdit`] of the items, which are `Clone + Debug + PartialEq`. The generated
/// [`FormModel::apply`] applies one and returns its inverse.
///
/// On an enum of unit variants and variants holding one form value (`Card(Card)`), one [`VariantKey`] per payload
/// variant (`T::KEYS.bank_transfer`, keyed `bank-transfer`): only the active variant is checked and shown, its
/// fields under the variant key. A struct embeds it as a `nested` field. Variants take `rename = "key"`; the enum
/// takes `crate`, `check` and `context`.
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
/// - `context = Type`: [`FormModel::Context`]; conditions and field option expressions read it as `context`.
///   Nested values and list items take the context their parent's [`Provide`]s: `()`, the same type
///   (`#[derive(FormContext)]`), or a part the app projects with an `impl Provide<Part> for Type`.
/// - `defaults(option, ..)`: field options every field starts with, overridden by its own: `on = ..` and the
///   [`FieldSpec`] options of every kind, e.g. `defaults(commit_on_submit, on = Blur)`.
/// - `edit(attr, ..)`: attributes of the generated `<Type>Edit`, e.g. `edit(derive(serde::Serialize,
///   serde::Deserialize))` to store edits; it always derives `Clone`, `Debug` and `PartialEq`.
/// - `crate = path`: path of `egui_mineral_model` (or `egui_mineral`, which re-exports it).
///
/// On a field:
/// - `label = expr`, `supporting = expr`: literal or message id ([`Label`]); the default label is the humanized
///   field name. `message = "id"`, `supporting_message = "id"`: the same as a [`Label::Message`].
/// - `required`: blank fails ([`Blank`] types only); `check = expr`: a [`Validator`], repeatable, run in order.
/// - `on = Change | Blur | Submit`: [`ValidateOn`].
/// - `kind = Name`: widget kind, a [`kind`] marker by its name (`kind = Slider`) or an app's [`FieldKind`]
///   (`kind = Stars`, `kind = my::Stars`); default the value type's [`FieldInput::Kind`]. `choices` with
///   `kind = Steps` steps through them as - value + instead of a pick.
/// - `nested`: a nested `Form` value, or an `Option` of one ([`OptionalKey`], fields while present); `list`: a `Vec` of `Form` values, `key = path` (`fn(&Item) -> impl Hash + Debug`)
///   keys its items ([`ListKey::keyed`]), `sort_by = path` (`fn(&Item, &Item) -> Ordering`) shows them in that order
///   ([`ListKey::sorted_by`]).
/// - `rename = "key"`, `skip`.
/// - `show_if = expr`: `bool` expression over `self` (and `context`), e.g. `show_if = self.advanced`
///   ([`FieldKey::show_if`]); while `false` the field is neither shown nor checked. `enabled_if = expr`: `false`
///   greys it out ([`FieldSpec::disabled`]) and skips its checks.
/// - `section = expr`: a section heading titled `expr` ([`Label`]) opens at the field ([`VisitSection`]); a UI
///   shows it before the first field of the section shown, up to the next heading.
/// - any other `name` or `name = expr`: the [`FieldSpec`] option method of the kind, `.name(true)` or
///   `.name(expr)` (`masked`, `rows = 3`, `choices = ROLES`, `range = 0.0..=50.0`, an app kind's
///   `with_options = StepOptions { .. }`); `self` is the form value.
///   `label` and `supporting` take expressions the same way.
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
/// A nested value's context must be one its parent's context [`Provide`]s:
///
/// ```compile_fail
/// use egui_mineral_model::form::{Form, FormContext};
///
/// #[derive(FormContext)]
/// struct Admin(bool);
/// struct Guest;
///
/// #[derive(Default, Form)]
/// #[form(context = Admin)]
/// struct Inner {
///     #[form(show_if = context.0)]
///     name: String,
/// }
///
/// #[derive(Default, Form)]
/// #[form(context = Guest)]
/// struct Outer {
///     #[form(nested)]
///     inner: Inner,
/// }
/// ```
pub use egui_mineral_macros::{Form, FormContext, Pick};
pub use input::{
    Action, Blank, ChoiceKey, Choices, FieldInput, FieldKind, FieldValue, Label, NumberOptions, OptionalKind,
    TextOptions, kind,
};
pub use model::{
    FieldCheck, FieldId, FieldKey, FieldPath, FormModel, KeyName, ListKey, NestedKey, OptionalKey, Provide, Report,
    Validation, VariantKey,
};
pub use spec::{FieldSpec, FormKeys};
pub use state::{
    EditGesture, FieldState, FormEdit, FormPass, FormState, SubmitError, ValidateOn, ValidationError, Validator,
    item_salt,
};
pub use validators::{MaxLength, MinLength, NumberRange, Required};
pub use visit::{VisitField, VisitFields, VisitList, VisitNested, VisitOptional, VisitSection, VisitVariant};
