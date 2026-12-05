//! Form validation and submission over app-owned values. `#[derive(Form)]` declares a form on the value type `T`:
//! each field's key, accessors, label, kind options and rules live on the field, so the UI names a field only to
//! place it. A [`Form`](struct@Form) runs the rules ([`FormModel`]) every pass over the whole value, renders fields through
//! the stylekit's [`FieldWidget`]s in [`FormUi::rest`] or wherever [`FormUi::show`] places them, and drives
//! submission. [`FormState`] keeps only per-field meta state (dirty, touched, shown errors) and the submission;
//! the values stay in `T`, so a submit hands back nothing to extract.
//!
//! ```
//! use egui_mineral::form::{Form, FormModel, MinLength, Validation, ValidationError};
//!
//! #[derive(Default, Form)]
//! #[form(check = Self::passwords_match)]
//! struct Signup {
//!     #[form(label = "Name", required, check = MinLength(3))]
//!     name: String,
//!     #[form(label = "Password", required, masked)]
//!     password: String,
//!     #[form(label = "Confirm password", masked)]
//!     confirm: String,
//! }
//!
//! impl Signup {
//!     fn passwords_match(&self, v: &mut Validation<'_, Self>) {
//!         if self.confirm != self.password {
//!             v.error(Self::KEYS.confirm, ValidationError::new("mismatch", "Passwords differ"));
//!         }
//!     }
//! }
//!
//! let report = Signup::default().report(&egui_mineral::i18n::AsciiFormat::default());
//! assert_eq!(report.first_invalid(), Some(&Signup::KEYS.name.into()));
//! ```
//!
//! Labels and help texts take literals or message ids (`label = msg::SIGNUP_NAME`); `#[form(messages = msg)]` on
//! the type looks up `<type>-<field>` for every label and its `.supporting` attribute for the help text. Options of
//! a field's kind pass through to [`FieldSpec`] methods (`masked`, `rows = 3`, `choices = ROLES`,
//! `range = 0.0..=50.0`), with `self` in scope for options computed from the value.
//!
//! `Option<T>` keeps `T`'s widget and only means the field may be empty ([`OptionalKind`]): `Option<String>` is a
//! text field, `Option<u32>` a number field. `choices = ..` makes a field a pick ([`kind::Pick`] for `T`, always
//! holding a choice; [`kind::OptionalPick`] for `Option<T>`), and `#[derive(Pick)]` on an app enum makes pick its
//! default kind.
//!
//! Forms that apply each edit at once (inspectors, settings) drop the submit control
//! ([`Form::submit_control`]) and read [`FormResponse::edits`]; [`FieldSpec::commit_on_submit`] makes typed text
//! one edit per Enter or focus loss, and [`Form::mixed`] shows fields standing for several differing values.
//!
//! # Layout
//!
//! Layouts are Rust functions over a [`FormUi`]: [`FormUi::show`] places a field, [`FormUi::within`] a
//! [`Container`] ([`Row`], [`Column`], [`Table`], kit form grids) sized per child by [`FormUi::cell`],
//! [`FormUi::labelled`] names a group in the label column, [`FormUi::nested`], [`FormUi::variant`] and
//! [`FormUi::list_with`] descend. A layout returns its actions as `Vec<A>`, which the caller reads from
//! [`FormResponse::inner`]. A stylekit's `view!` writes the same calls as a template; each `fn` it declares is a
//! plain `fn name(f: &mut FormUi<'_, '_, Kit, T>, extra..) -> Vec<A>`, so templates and hand-written layouts
//! call each other. A layout over no value (`T = ()`) lays out buttons and text the same way, in a form through
//! [`FormUi::unbound`] or on any `Ui` through [`layout`].
//!
//! Each node lowers to one [`FormUi`] (or [`ListItem`]) call; the grammar only grows by naming a new one. The grammar is
//! frozen: changes are additive, and `egui_mineral_macros` pins what its corpus expands to. A stylekit's `view!` is
//! behind its `view` feature (default).
//!
//! - `fn name<G..>(bind p: T, context c: C, extra: Ty.., prop: Ty = default..) -> A where .. { .. }`: `p` names
//!   the value (`&T` in expressions, `p.field` the field's key); without `bind` the layout is over no value.
//!   `context c: C` binds `c: &C`, the value's [`FormModel::Context`] ([`FormUi::context`]). `-> A` makes the fn
//!   return `Vec<A>`. Params with a default become the fields of a generated `<Name>Props` (owned types), taken
//!   by `<name>_with(f, extra.., props)`; `name(f, extra..)` uses the defaults. Generics and the `where` clause go
//!   to both fns and `<Name>Props`.
//! - Children need no separator; a `,` ends an item that ends in an expression (`name: expr` props, events,
//!   mapped calls). Props (`name: expr`), flags (`name`, which sets `true`) and builder calls of any arity
//!   (`.name(a, b)`) come first in a block; braces after a field or call hold its props when they start with one,
//!   else they are a Rust block.
//! - `bind.field { props }`: the field with its [`FieldWidget::Props`] setters. A field placed twice gets the
//!   occurrence in its widget salt ([`FieldCtx::salt`]).
//! - `event => action` on a field, widget or container: pushes `action` when the response's `event()` holds
//!   (`clicked`, `changed`, `lost_focus`..). `event => set p.field = expr` or `event => { set ..; set ..; }`
//!   writes fields in order as user edits ([`FormUi::set`], [`FormUi::set_list`] for a list).
//! - `cell.stretch`, `cell.stretch: weight`, `cell.width: points`, `cell.align: top|center|bottom|start|end` on any
//!   child: its [`Cell`].
//! - `Row`, `Column` (prop `gap`, default [`FormKit::spacing`]), `Row(label)` under a [`FormUi::labelled`] label,
//!   `Buttons` (a [`Row`] aligned to the end), `Table` (props `headings: [..]`, `columns: n`, `.heading(column, label)`; headings default to the first row's field labels), `Spacer`, `Section(title)` (a heading; with children, [`FormUi::section_with`]),
//!   `Text(text)`, `Note(text)` ([`FormUi::text`]), `Divider`, `Submit`, `FormError`, `InlineLabel`
//!   ([`FormUi::inline_label`]), `HiddenLabel` ([`FormUi::hidden_label`]); `Filtered(keep) { .. }` ([`FormUi::filtered`]), `Enabled(cond) { .. }`
//!   ([`FormUi::enabled`]); `ListAdd(p.list, label) { make: expr }` ([`FormUi::list_add`], `make` defaulting to
//!   `Default::default`).
//! - `Name(args..) { props, children }`: `Name::new(salt, args..)` with props as builder calls, a [`Container`]
//!   with children, else a widget. `key: salt` replaces the default salt `<fn-name>-<n>`.
//! - `path(p, args..)`, `path(p.field, args..)`, `path(p[key], args..)`: a layout fn on the value, a nested
//!   field, or the nested value of a [`NestedKey`] expression ([`FormUi::nested`]); `path(args..)` one over no
//!   value; its actions
//!   join this layout's ([`IntoActions`]), `=> map` converts them (`=> Act::Child`). `path(..) { props }` calls
//!   `path_with(.., PathProps { props, ..Default::default() })`.
//! - `..p`: [`FormUi::rest`], the fields not placed yet.
//! - `let`, `if`, `if let`, `match`, `for` as in Rust, their blocks holding items; expressions see `bind` and run
//!   before the item borrows the form, so they yield owned values.
//! - `match p.field { .. }` on a nested enum field: an arm `Enum::Variant(x)` (or `A(x) | B(x)`) places the
//!   fields of the active variant's value as `x.field`; guards see `x` as the value; other arms place items on
//!   `p`.
//! - `for x in p.list [options] { .. }`, `for (x, item) in ..`: [`FormUi::list_with`] with the [`ListControls`]
//!   options as builder calls (`divider`, `remove`, `reorder`, `drag`, `cells`, `append: label`, `make: expr` for
//!   the appended item, `.label(ListAction::Add, "..")`); `item` is the [`ListItem`]. `Controls(item)` in the body
//!   places the item controls there ([`ListItem::controls`]), taking `remove`, `reorder` and `drag`. `for .. in p.list [..] => rows`
//!   binds the row rects for the items after it, `=> *place` assigns them.
//! - `{ .. }`: Rust statements with `f` as the [`FormUi`] and `actions` as the `Vec<A>`, e.g.
//!   `{ if cond { actions.push(Act::Go) } }`.
//!
//! Forms that arrive as data at runtime (plugin or server forms) use a [`DynSchema`] of keyed [`DynCell`]s of the
//! core kinds, its values in [`DynValues`] and a [`DynForm`] binding the two, driven by the same
//! [`Form`](struct@Form), [`FormState`], validators and kit [`FieldWidget`]s. A kit lists the kinds it renders in
//! [`DynWidgets::WIDGETS`]; [`DynSchema::unsupported`] finds the fields it cannot show.

#[cfg(test)]
mod capabilities;
mod dynamic;
mod label_grid;
mod placement;
#[cfg(test)]
mod tests;
mod ui;

use std::sync::Arc;

use egui::Id;

use crate::{i18n::LocaleFormat, semantic::KeyedSalt, widget::MineralUi};
pub(crate) fn field_id(salt: &KeyedSalt) -> Id {
    Id::unique(salt.id_salt())
}

type FormRule<'a, T> = Box<dyn Fn(&T, &mut Validation<'_, T>) + 'a>;

pub use dynamic::{
    DynCell, DynEdit, DynField, DynForm, DynInput, DynRender, DynSchema, DynTable, DynValue, DynValues, DynWidgets,
};
pub use egui_mineral_model::form::*;
pub use label_grid::{LabelGrid, LabelRows};
pub use placement::{Cell, Column, Container, FormRow, LabelSlot, PlaceRender, Placement, Row, Table};
pub use ui::{
    FieldCtx, FieldWidget, FormFields, FormKit, FormKitControls, FormSpacing, FormUi, Interaction, IntoActions,
    ListAction, ListControl, ListControls, ListItem, SetKey, SubmitControl, TextRole, keys_of, layout, rest,
    show_field,
};

/// Returned by [`Form::show_with`] for a form over `T`.
#[non_exhaustive]
pub struct FormResponse<T: FormModel, R = ()> {
    /// Form container.
    pub response: egui::Response,
    /// What the fields closure returned.
    pub inner: R,
    /// `true` on the pass a valid submission starts; the values are in the bound `T`.
    pub submitted: bool,
    /// Some field was edited since the last finished submit ([`FormState::is_dirty`]).
    pub dirty: bool,
    /// Every shown field and the form pass their rules this pass.
    pub valid: bool,
    /// On a rejected submit: the first field in check order with an error, e.g. to switch to its wizard step.
    pub first_invalid: Option<FieldPath>,
    /// User edits of this pass in order, typed ([`FormModel::Edit`], e.g. the derived `<T>Edit`): field values
    /// once per commit for [`FieldSpec::commit_on_submit`] text, else per edit, clicked [`Action`] fields and
    /// list changes ([`FormUi::list`]). Apps that apply each change at once (inspectors, settings) match them
    /// exhaustively into their own edit or undo records.
    pub edits: Vec<T::Edit>,
    /// [`Self::edits`] by path, including edits of fields outside `T`'s declaration ([`FormUi::bind`]).
    pub paths: Vec<FormEdit>,
    /// Edit gesture steps of this pass, e.g. to record an undo step when one ends.
    pub gesture: EditGesture,
    /// Response id of each field widget shown, in order; [`Self::field_id`] looks one up.
    pub widgets: Vec<(FieldId, egui::Id)>,
    /// Field holding typed text not yet written to the value ([`FieldSpec::commit_on_submit`]), e.g. to preview it
    /// or to commit it before an undo or a command: [`edit::commit_pending`](crate::edit::commit_pending) before
    /// the next show writes it in that pass and reports it in [`Self::edits`].
    pub pending: Option<Pending<T::Edit>>,
}

/// Draft of a field not yet written to the form value ([`FormResponse::pending`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending<E> {
    /// Field holding the draft.
    pub path: FieldPath,
    /// What a commit would report in [`FormResponse::edits`], for a preview; `None` while the draft has no value
    /// (unparsed text) or the field no typed edit. Not applied: the form value and its dirty state stay as they
    /// were.
    pub edit: Option<E>,
}

impl<T: FormModel, R: std::fmt::Debug> std::fmt::Debug for FormResponse<T, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormResponse")
            .field("inner", &self.inner)
            .field("submitted", &self.submitted)
            .field("edits", &self.edits)
            .finish_non_exhaustive()
    }
}

impl<T: FormModel, R> FormResponse<T, R> {
    /// Field, nested value or list `key` of `T`, or a field inside it, was edited this pass.
    pub fn edited(&self, key: impl KeyName<Owner = T>) -> bool {
        self.edited_at(&FieldPath::from_key(key))
    }

    /// [`Self::edited`] by path, e.g. for a field of a list item or one bound outside the declaration.
    pub fn edited_at(&self, path: &FieldPath) -> bool {
        self.paths.iter().any(|e| e.path().starts_with(path))
    }

    /// Response id of the widget of `field` this pass (focus, scroll to it); `None` for a field not shown.
    pub fn field_id(&self, field: impl Into<FieldId>) -> Option<egui::Id> {
        ui::widget_of(&self.widgets, field.into())
    }
}

/// Form driver over the app's value `T`: validation timing, submit and error state in a [`FormState`], kept in
/// egui's temporary memory under the form salt unless the app holds it ([`Self::state`]).
#[must_use = "call .show(..)"]
pub struct Form<'a, T: FormModel> {
    salt: KeyedSalt,
    state: Option<&'a mut FormState>,
    value: &'a mut T,
    context: &'a T::Context,
    rules: Vec<FormRule<'a, T>>,
    submit_label: Option<String>,
    locale: Option<Arc<dyn LocaleFormat>>,
    pending: bool,
    mixed: ui::Mixed<'a>,
    submit: bool,
    submit_on_enter: bool,
}

impl<T: FormModel> std::fmt::Debug for Form<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form").finish_non_exhaustive()
    }
}

impl<'a, T: FormModel<Context = ()>> Form<'a, T> {
    /// `id_salt` salts field ids, derives the agent key and keys the form state; `value` holds the field values
    /// and their rules.
    pub fn new(id_salt: impl Into<KeyedSalt>, value: &'a mut T) -> Self {
        Self::with_context(id_salt, value, &())
    }
}

impl<'a, T: FormModel> Form<'a, T> {
    /// [`Self::new`] for a value whose conditions read the app `context` ([`FormModel::Context`]).
    pub fn with_context(id_salt: impl Into<KeyedSalt>, value: &'a mut T, context: &'a T::Context) -> Self {
        Self {
            salt: id_salt.into(),
            state: None,
            value,
            context,
            rules: Vec::new(),
            submit_label: None,
            locale: None,
            pending: false,
            mixed: ui::Mixed::Fields(&[]),
            submit: true,
            submit_on_enter: false,
        }
    }

    /// Form state the app holds instead of egui's memory, e.g. to set server errors
    /// ([`FormState::finish_submit`]), request a submit or persist it.
    pub fn state(mut self, state: &'a mut FormState) -> Self {
        self.state = Some(state);
        self
    }

    /// Fields whose value stands for several differing values, e.g. of a multi-object selection; their inputs
    /// show blank or indeterminate ([`FieldCtx::mixed`]).
    pub fn mixed(mut self, fields: &'a [FieldPath]) -> Self {
        self.mixed = ui::Mixed::Fields(fields);
        self
    }

    /// [`Self::mixed`] for every field, e.g. an inspector over a multi-selection that does not compare values.
    pub fn mixed_all(mut self) -> Self {
        self.mixed = ui::Mixed::All;
        self
    }

    /// `false` leaves out the submit control ([`FormUi::submit`]), for forms whose edits apply at once
    /// ([`FormResponse::edits`]); the form error still shows. Default `true`.
    pub fn submit_control(mut self, submit: bool) -> Self {
        self.submit = submit;
        self
    }

    /// `true` submits on Enter in a field (its typed text committed first) without a drawn submit control, e.g. a
    /// dialog whose OK button lives outside the form presses it on [`FormResponse::submitted`]. Default `false`:
    /// Enter submits only through [`FormUi::submit`].
    pub fn submit_on_enter(mut self, submit_on_enter: bool) -> Self {
        self.submit_on_enter = submit_on_enter;
        self
    }

    /// Parses locale-formatted input in validators instead of [`I18n::format`](crate::i18n::I18n::format).
    pub fn locale(mut self, locale: Arc<dyn LocaleFormat>) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Check run after [`FormModel::validate`] every pass, for rules that depend on app state outside `T`.
    pub fn rule(mut self, rule: impl Fn(&T, &mut Validation<'_, T>) + 'a) -> Self {
        self.rules.push(Box::new(rule));
        self
    }

    /// Overrides the kit's own submit label.
    pub fn submit_label(mut self, submit_label: impl Into<String>) -> Self {
        self.submit_label = Some(submit_label.into());
        self
    }

    /// Keeps a valid submit in flight ([`FormState::submitting`], no re-submit) until
    /// [`FormState::finish_submit`], e.g. for a server round trip; otherwise it finishes at once, clearing the
    /// dirty flags.
    pub fn pending_submit(mut self) -> Self {
        self.pending = true;
        self
    }

    fn report(&self, locale: &dyn LocaleFormat) -> Report {
        let mut report = Report::default();
        let mut v = Validation::new(&*self.value, self.context, locale, &mut report);
        self.value.validate(&mut v);
        for rule in &self.rules {
            rule(self.value, &mut v);
        }
        report
    }

    /// `add` places the fields and controls through [`FormUi`] ([`FormUi::footer`] for the kit's error and
    /// submit control). Stylekits wrap it in their own `show`.
    pub fn show_with<K, R>(
        mut self,
        ui: &mut MineralUi<'_, K>,
        add: impl FnOnce(&mut FormUi<'_, '_, K, T>) -> R,
    ) -> FormResponse<T, R> {
        use crate::kit::state::TempState as _;
        let rt = ui.rt();
        let locale = self.locale.clone().unwrap_or_else(|| rt.core().i18n().format());
        let controls = ui::SubmitOptions {
            submit: self.submit,
            label: self.submit_label.take(),
        };
        let memory_id = field_id(&self.salt).with("mineral::form_state");
        let mut app = self.state.take();
        let mut memory = match app {
            Some(_) => FormState::default(),
            None => FormState::load(ui.ctx(), memory_id),
        };
        let state: &mut FormState = app.as_deref_mut().unwrap_or(&mut memory);
        let scope = ui.scope(|ui| {
            let ui = &mut rt.ui(ui);
            let requested = state.take_submit_request();
            let start = self.report(locale.as_ref());
            let mut pass = ui::Pass::new(&self.salt, &mut *state, &start, self.mixed, &controls);
            let mut typed = ui::Edits::default();
            let inner = add(&mut FormUi {
                ui: ui.reborrow(),
                pass: &mut pass,
                value: &mut *self.value,
                context: self.context,
                prefix: None,
                placed: Vec::new(),
                edits: &mut typed,
            });
            let ui::Pass {
                fields,
                widgets,
                edits,
                gesture,
                submit,
                control,
                pending,
                ..
            } = pass;
            let changed = !edits.is_empty();
            let mut report = if changed { self.report(locale.as_ref()) } else { start };
            state.sync(&report, &fields);
            // Enter in a field submits through a submit control or `submit_on_enter`.
            let enter = submit && (control.is_some() || self.submit_on_enter);
            let attempted = control == Some(true) || enter || requested;
            if attempted {
                // Edits through `FormUi::value_mut` reach the rules here.
                if !changed {
                    report = self.report(locale.as_ref());
                    state.sync(&report, &fields);
                }
                repaint(ui.ctx());
            }
            let submitted = attempted && state.submit(&report, &fields);
            if submitted && !self.pending {
                state.finish_submit(Ok(()));
            }
            let first_invalid = (attempted && !submitted)
                .then(|| report.first_invalid().cloned())
                .flatten();
            let (dirty, valid) = (state.is_dirty(), report.is_valid());
            (
                inner,
                submitted,
                first_invalid,
                (edits, typed.done),
                gesture,
                widgets,
                pending.map(|path| Pending {
                    path,
                    edit: typed.pending,
                }),
                dirty,
                valid,
            )
        });
        if app.is_none() {
            memory.store(ui.ctx(), memory_id);
        }
        let (inner, submitted, first_invalid, (paths, edits), gesture, widgets, pending, dirty, valid) = scope.inner;
        FormResponse {
            response: scope.response,
            inner,
            submitted,
            dirty,
            valid,
            first_invalid,
            edits,
            paths,
            gesture,
            widgets,
            pending,
        }
    }
}

impl crate::kit::state::TempState for FormState {}

// Errors shown by a submit appear after the fields and footer drew this pass.
#[expect(clippy::disallowed_methods, reason = "one pass after a submit attempt")]
fn repaint(ctx: &egui::Context) {
    ctx.request_repaint();
}
