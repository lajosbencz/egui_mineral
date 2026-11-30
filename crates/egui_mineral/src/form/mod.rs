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
//! Forms that apply each edit at once (inspectors, settings) drop the submit control
//! ([`Form::submit_control`]) and read [`FormResponse::edits`]; [`FieldSpec::commit_on_submit`] makes typed text
//! one edit per Enter or focus loss, and [`Form::mixed`] shows fields standing for several differing values.
//!
//! # Layout
//!
//! Layouts are Rust functions over a [`FormUi`]: [`FormUi::show`] places a field, [`FormUi::within`] a
//! [`Container`] ([`Row`], [`Column`], kit form grids) sized per child by [`FormUi::cell`], [`FormUi::nested`],
//! [`FormUi::variant`] and [`FormUi::list_with`] descend, [`FormUi::emit`] hands an action to the caller
//! ([`FormResponse::action`]). A stylekit's `view!` writes the same calls as a template; each `fn` it declares is a
//! plain `fn name(f: &mut FormUi<'_, '_, '_, Kit, T>, extra..)`, so templates and hand-written layouts call each
//! other.
//!
//! - `fn name(bind: T, extra: Ty..) { .. }`: `bind` names the value: `&T` in expressions, `bind.field` the
//!   field's key.
//! - Items are comma separated, the comma optional after `}` or `;`; props (`name: expr`) and flags (`name`, which
//!   sets `true`) come first in a block.
//! - `bind.field { props }`: the field with its [`FieldWidget::Props`] setters. A field placed twice gets the
//!   occurrence in its widget salt ([`FieldCtx::salt`]).
//! - `cell.stretch`, `cell.stretch: weight`, `cell.width: points`, `cell.align: top|center|bottom|start|end` on any
//!   child: its [`Cell`].
//! - `Row`, `Column` (prop `gap`), `Spacer`, `Section(title)`, `Divider`, `Submit`, `FormError`;
//!   `Filtered(keep) { .. }` ([`FormUi::filtered`]), `Enabled(cond) { .. }` ([`FormUi::enabled`]).
//! - `Name(args..) { props, children }`: `Name::new(salt, args..)` with props as builder calls, a [`Container`]
//!   with children, else a widget; `on: action` emits on a click. `key: salt` replaces the default salt
//!   `<fn-name>-<n>`.
//! - `path(bind, args..)`, `path(bind.field, args..)`: a layout fn on the value or a nested field.
//! - `..bind`: [`FormUi::rest`], the fields not placed yet.
//! - `let`, `if`, `if let`, `match`, `for` as in Rust, their blocks holding items; expressions see `bind` and run
//!   before the item borrows the form, so they yield owned values.
//! - `match bind.field { .. }` on a nested enum field: an arm `Enum::Variant(x)` (or `A(x) | B(x)`) places the
//!   fields of the active variant's value as `x.field`; guards see `x` as the value; other arms place items on
//!   `bind`.
//! - `for item in bind.list [options] { .. }`: [`FormUi::list_with`] with the [`ListControls`] options as builder
//!   calls (`divider`, `remove`, `reorder`, `append: label`, `make: expr` for the appended item).
//! - `{ .. }`: Rust statements with `f` as the [`FormUi`], e.g. `{ if cond { f.emit(Act::Go) } }`.
//!
//! Forms that arrive as data at runtime (plugin or server forms) use [`DynForm`]: keyed [`DynCell`]s of the core
//! kinds, driven by the same [`Form`](struct@Form), [`FormState`], validators and kit [`FieldWidget`]s. A kit lists
//! the kinds it renders in [`DynWidgets::WIDGETS`]; [`DynForm::unsupported`] finds the fields it cannot show.

mod dynamic;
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

pub use dynamic::{DynCell, DynField, DynForm, DynInput, DynRender, DynTable, DynWidgets};
pub use egui_mineral_model::form::*;
pub use placement::{Cell, Column, Container, FormRow, LabelSlot, PlaceRender, Placement, Row};
pub use ui::{
    FieldCtx, FieldWidget, FormFields, FormKit, FormKitControls, FormUi, ListControl, ListControls, ListItem,
    SubmitControl, keys_of, show_field,
};

/// Returned by [`Form::show_with`].
#[derive(Debug)]
#[non_exhaustive]
pub struct FormResponse<R = ()> {
    /// Form container.
    pub response: egui::Response,
    /// What the fields closure returned.
    pub inner: R,
    /// `true` on the pass a valid submission starts; the values are in the bound `T`.
    pub submitted: bool,
    /// On a rejected submit: the first field in check order with an error, e.g. to switch to its wizard step.
    pub first_invalid: Option<FieldPath>,
    /// User edits of this pass in order: field values once per commit for [`FieldSpec::commit_on_submit`] text,
    /// else per edit, and list changes ([`FormUi::list`]). Apps that apply each change at once (inspectors,
    /// settings) map them to their own edit or undo records.
    pub edits: Vec<FormEdit>,
    /// Response id of each field widget shown, in order; [`Self::field_id`] looks one up.
    pub widgets: Vec<(FieldId, egui::Id)>,
    /// Last action [`FormUi::emit`] sent this pass; [`Self::action`] reads it typed.
    pub action: Option<Box<dyn std::any::Any>>,
}

impl<R> FormResponse<R> {
    /// [`Self::edits`] holds a [`FormEdit::Field`] of `field`.
    pub fn edited(&self, field: impl Into<FieldId>) -> bool {
        let field = field.into();
        self.edits
            .iter()
            .any(|e| matches!(e, FormEdit::Field(p) if p.id() == field))
    }

    /// Response id of the widget of `field` this pass (focus, scroll to it); `None` for a field not shown.
    pub fn field_id(&self, field: impl Into<FieldId>) -> Option<egui::Id> {
        ui::widget_of(&self.widgets, field.into())
    }

    /// Last action [`FormUi::emit`] sent this pass, if it is an `A`.
    pub fn action<A: std::any::Any>(&self) -> Option<&A> {
        self.action.as_deref()?.downcast_ref()
    }
}

/// Form driver over the app's value `T`: validation timing, submit and error state in a [`FormState`].
#[must_use = "call .show(..)"]
pub struct Form<'a, T: FormModel> {
    salt: KeyedSalt,
    state: &'a mut FormState,
    value: &'a mut T,
    context: &'a T::Context,
    rules: Vec<FormRule<'a, T>>,
    submit_label: Option<String>,
    locale: Option<Arc<dyn LocaleFormat>>,
    pending: bool,
    mixed: &'a [FieldPath],
    submit: bool,
}

impl<T: FormModel> std::fmt::Debug for Form<'_, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form").finish_non_exhaustive()
    }
}

impl<'a, T: FormModel<Context = ()>> Form<'a, T> {
    /// `id_salt` salts field ids and derives the agent key; `state` persists across passes; `value` holds the
    /// field values and their rules.
    pub fn new(id_salt: impl Into<KeyedSalt>, state: &'a mut FormState, value: &'a mut T) -> Self {
        Self::with_context(id_salt, state, value, &())
    }
}

impl<'a, T: FormModel> Form<'a, T> {
    /// [`Self::new`] for a value whose conditions read the app `context` ([`FormModel::Context`]).
    pub fn with_context(
        id_salt: impl Into<KeyedSalt>,
        state: &'a mut FormState,
        value: &'a mut T,
        context: &'a T::Context,
    ) -> Self {
        Self {
            salt: id_salt.into(),
            state,
            value,
            context,
            rules: Vec::new(),
            submit_label: None,
            locale: None,
            pending: false,
            mixed: &[],
            submit: true,
        }
    }

    /// Fields whose value stands for several differing values, e.g. of a multi-object selection; their inputs
    /// show blank or indeterminate ([`FieldCtx::mixed`]).
    pub fn mixed(mut self, fields: &'a [FieldPath]) -> Self {
        self.mixed = fields;
        self
    }

    /// `false` leaves out the submit control ([`FormUi::submit`]), for forms whose edits apply at once
    /// ([`FormResponse::edits`]); the form error still shows. Default `true`.
    pub fn submit_control(mut self, submit: bool) -> Self {
        self.submit = submit;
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
        add: impl FnOnce(&mut FormUi<'_, '_, '_, K, T>) -> R,
    ) -> FormResponse<R> {
        let rt = ui.rt();
        let locale = self.locale.clone().unwrap_or_else(|| rt.core().i18n().format());
        let controls = ui::SubmitOptions {
            submit: self.submit,
            label: self.submit_label.take(),
        };
        let scope = ui.scope(|ui| {
            let ui = &mut rt.ui(ui);
            let requested = self.state.take_submit_request();
            let start = self.report(locale.as_ref());
            let mut pass = ui::Pass::new(&self.salt, &mut *self.state, &start, self.mixed, &controls);
            let inner = add(&mut FormUi {
                ui: &mut *ui,
                pass: &mut pass,
                value: &mut *self.value,
                context: self.context,
                prefix: None,
                placed: Vec::new(),
            });
            let ui::Pass {
                fields,
                widgets,
                edits,
                submit,
                control,
                action,
                ..
            } = pass;
            let changed = !edits.is_empty();
            let mut report = if changed { self.report(locale.as_ref()) } else { start };
            self.state.sync(&report, &fields);
            // Enter in a field submits only through a submit control.
            let attempted = control == Some(true) || (submit && control.is_some()) || requested;
            if attempted {
                // Edits through `FormUi::value` or a render that skipped `FieldCtx::changed` reach the rules here.
                if !changed {
                    report = self.report(locale.as_ref());
                    self.state.sync(&report, &fields);
                }
                repaint(ui.ctx());
            }
            let submitted = attempted && self.state.submit(&report, &fields);
            if submitted && !self.pending {
                self.state.finish_submit(Ok(()));
            }
            let first_invalid = (attempted && !submitted)
                .then(|| report.first_invalid().cloned())
                .flatten();
            (inner, submitted, first_invalid, edits, widgets, action)
        });
        let (inner, submitted, first_invalid, edits, widgets, action) = scope.inner;
        FormResponse {
            response: scope.response,
            inner,
            submitted,
            first_invalid,
            edits,
            widgets,
            action,
        }
    }
}

// Errors shown by a submit appear after the fields and footer drew this pass.
#[expect(clippy::disallowed_methods, reason = "one pass after a submit attempt")]
fn repaint(ctx: &egui::Context) {
    ctx.request_repaint();
}
