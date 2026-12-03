use std::{borrow::Cow, collections::HashMap};

use serde::{Deserialize, Serialize};

use super::{FieldId, FieldPath, Report};
use crate::{
    i18n::{self, Arg, LocaleFormat},
    semantic::{AsSalt, Salt},
};

/// Field or form error; [`Self::message`] resolves the text for display. Built with [`Self::new`] or
/// [`Self::localized`]; the fields are read-only data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ValidationError {
    /// Stable code; also the Fluent message id unless `text` is set.
    pub code: Cow<'static, str>,
    /// Fluent arguments for `code`; ignored when `text` is set.
    pub args: Vec<(Cow<'static, str>, Arg<'static>)>,
    /// Literal, already localized text.
    pub text: Option<Cow<'static, str>>,
}

impl ValidationError {
    /// Literal text.
    pub fn new(code: impl Into<Cow<'static, str>>, text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            code: code.into(),
            args: Vec::new(),
            text: Some(text.into()),
        }
    }

    /// Catalog message resolved at display time; its id is the code.
    pub fn localized<'a, const N: usize>(message: impl i18n::IntoMessage<'a, N>) -> Self {
        let message = message.into_message();
        Self {
            code: Cow::Borrowed(message.id()),
            args: message
                .args()
                .iter()
                .map(|(name, value)| (Cow::Owned((*name).to_owned()), value.clone().into_owned()))
                .collect(),
            text: None,
        }
    }

    /// Display text: `text` if set, else the message `code` in the active locale with `args`.
    pub fn message(&self, i18n: &i18n::I18n) -> String {
        if let Some(t) = &self.text {
            return t.to_string();
        }
        let args: Vec<(&str, Arg<'_>)> = self.args.iter().map(|(k, v)| (k.as_ref(), v.clone())).collect();
        i18n.lookup(&self.code, &args)
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text.as_deref().unwrap_or(&self.code))
    }
}

impl std::error::Error for ValidationError {}

/// Check of a field value of type `V`; `locale` parses locale-formatted input (numbers, dates).
pub trait Validator<V: ?Sized>: Send + Sync {
    /// Never sees a blank value when called through [`FieldCheck::check`](super::FieldCheck::check).
    ///
    /// # Errors
    /// [`ValidationError`] describing why `value` is rejected.
    fn validate(&self, value: &V, locale: &dyn LocaleFormat) -> Result<(), ValidationError>;
}

impl<V: ?Sized, F: Fn(&V, &dyn LocaleFormat) -> Result<(), ValidationError> + Send + Sync> Validator<V> for F {
    fn validate(&self, value: &V, locale: &dyn LocaleFormat) -> Result<(), ValidationError> {
        self(value, locale)
    }
}

/// When a field's shown error updates on its own (submit always updates every field).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ValidateOn {
    /// On every edit and on focus loss.
    Change,
    /// On focus loss.
    #[default]
    Blur,
    /// Only on submit; a field showing an error ([`FieldState::visible_error`]) re-validates on each edit until it
    /// passes.
    Submit,
}

/// Meta state of one form field; its value lives in the app's `T`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FieldState {
    dirty: bool,
    touched: bool,
    #[serde(skip)]
    pending: bool,
    #[serde(skip)]
    error: Option<ValidationError>,
    // Rule result of the last pass, shown on submit.
    #[serde(skip)]
    latest: Option<ValidationError>,
    // `error` came from `set_error` or a submission: kept until an edit of the field.
    #[serde(skip)]
    external: bool,
    #[serde(skip)]
    path: Option<FieldPath>,
}

impl FieldState {
    /// Edited through its input since the last successful submit; values set from code are not edits.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Lost focus or went through a submit; gates [`Self::visible_error`].
    pub fn touched(&self) -> bool {
        self.touched
    }

    /// Awaiting an async (e.g. server-side) check.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// Marks the field as awaiting an async check; [`FormState::set_error`] clears it.
    pub fn set_pending(&mut self, pending: bool) {
        self.pending = pending;
    }

    /// Shown validation result; not persisted.
    pub fn error(&self) -> Option<&ValidationError> {
        self.error.as_ref()
    }

    /// Records an edit through its input: marks dirty and drops a server error, which the edit answers.
    pub fn edited(&mut self) {
        self.dirty = true;
        if self.external {
            self.external = false;
            self.error = None;
        }
    }

    /// Records a focus loss: marks touched.
    pub fn blurred(&mut self) {
        self.touched = true;
    }

    /// Error to display: only after the field was touched or a submit was attempted.
    pub fn visible_error(&self) -> Option<&ValidationError> {
        self.error.as_ref().filter(|_| self.touched)
    }

    fn show(&mut self, error: ValidationError) {
        self.touched = true;
        self.error = Some(error);
        self.external = true;
        self.pending = false;
    }

    fn reveal(&mut self) {
        self.touched = true;
        if !self.pending && !self.external {
            self.error.clone_from(&self.latest);
        }
    }
}

/// Meta state of a form: fields by their path, and the submission. A UI pass drives it through
/// [`Self::field_mut`], [`Self::sync`] and [`Self::submit`]; `egui_mineral::form::Form` is one.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FormState {
    fields: HashMap<FieldId, FieldState>,
    #[serde(skip)]
    submitting: bool,
    #[serde(skip)]
    submit_requested: bool,
    #[serde(skip)]
    submit_count: u32,
    #[serde(skip)]
    form_error: Option<ValidationError>,
    #[serde(skip)]
    form_error_source: FormErrorSource,
    // Field of the edit gesture in progress.
    #[serde(skip)]
    gesture: Option<FieldId>,
}

// What set `FormState::form_error`, which decides when it updates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FormErrorSource {
    // A rule: follows the rules once shown.
    #[default]
    Rules,
    // Errors on fields not shown: clears once none is left.
    Hidden,
    // A submission: kept until the next submit.
    Server,
}

impl FormState {
    /// Tracks edit gestures for undo grouping: a `changed` field opens one (ending one open on another field) and
    /// `ended` (focus left, a pick, a drag released) closes it.
    pub fn track_gesture(&mut self, field: FieldId, changed: bool, ended: bool) -> EditGesture {
        let mut g = EditGesture::default();
        if changed && self.gesture != Some(field) {
            g.ended = self.gesture.is_some();
            g.began = true;
            self.gesture = Some(field);
        }
        if ended && self.gesture == Some(field) {
            self.gesture = None;
            g.ended = true;
        }
        g
    }

    /// `None` for a field the form neither checks nor shows; [`Self::sync`] drops the others each pass.
    pub fn field(&self, field: impl Into<FieldId>) -> Option<&FieldState> {
        self.fields.get(&field.into())
    }

    /// Inserts a default state on first access; `path` is kept for [`Self::touch`].
    pub fn field_mut(&mut self, path: impl Into<FieldPath>) -> &mut FieldState {
        let path = path.into();
        let f = self.fields.entry(path.id()).or_default();
        f.path = Some(path);
        f
    }

    /// `true` from a valid [`Self::submit`] until [`Self::finish_submit`]; blocks re-submit.
    pub fn submitting(&self) -> bool {
        self.submitting
    }

    /// Submit attempts, valid or not.
    pub fn submit_count(&self) -> u32 {
        self.submit_count
    }

    /// Error from a cross-field check or a failed submission.
    pub fn form_error(&self) -> Option<&ValidationError> {
        self.form_error.as_ref()
    }

    /// `true` when any field is dirty.
    pub fn is_dirty(&self) -> bool {
        self.fields.values().any(|f| f.dirty)
    }

    /// Every rule of the last pass passed (shown or not), no shown field or form error, no pending check.
    pub fn is_valid(&self) -> bool {
        self.form_error.is_none()
            && self
                .fields
                .values()
                .all(|f| f.error.is_none() && f.latest.is_none() && !f.pending)
    }

    /// Server-side or async validation result of the field at `path`; an error shows at once and stays until the
    /// field is edited.
    pub fn set_error(&mut self, path: impl Into<FieldPath>, error: Option<ValidationError>) {
        let f = self.field_mut(path);
        if let Some(e) = error {
            f.show(e);
        } else {
            f.error = None;
            f.external = false;
            f.pending = false;
        }
    }

    /// Shows the errors of the fields at or under `prefix` (a wizard step's fields or nested value) as a submit
    /// would; `true` when they all pass and none is pending, `false` when no field the form checked or showed
    /// matches.
    pub fn touch(&mut self, prefix: impl Into<FieldPath>) -> bool {
        let prefix = prefix.into();
        let (mut matched, mut valid) = (false, true);
        for f in self.fields.values_mut() {
            if f.path.as_ref().is_some_and(|p| p.starts_with(&prefix)) {
                f.reveal();
                matched = true;
                valid &= f.error.is_none() && f.latest.is_none() && !f.pending;
            }
        }
        matched && valid
    }

    /// Submits on the next pass of the form, as its submit control would.
    pub fn request_submit(&mut self) {
        self.submit_requested = true;
    }

    /// Ends a submission: `Ok` clears every dirty flag; each `Err` entry shows on its field until the field is
    /// edited, or on the form when it targets the form or a field neither checked nor shown (the last such entry
    /// wins).
    pub fn finish_submit(&mut self, result: Result<(), Vec<SubmitError>>) {
        self.submitting = false;
        match result {
            Ok(()) => self.fields.values_mut().for_each(|f| f.dirty = false),
            Err(errors) => errors.into_iter().for_each(|e| self.show_error(e)),
        }
    }

    fn show_error(&mut self, SubmitError { field, error }: SubmitError) {
        if let Some(f) = field.and_then(|id| self.fields.get_mut(&id)) {
            f.show(error);
        } else {
            self.form_error = Some(error);
            self.form_error_source = FormErrorSource::Server;
        }
    }

    /// Takes a [`Self::request_submit`] request.
    pub fn take_submit_request(&mut self) -> bool {
        std::mem::take(&mut self.submit_requested)
    }

    /// Submit attempt over `report`, after [`Self::sync`]: reveals every error and is `true` when valid; errors
    /// on fields `pass` did not show become the form error. A valid submission is [`Self::submitting`] until
    /// [`Self::finish_submit`].
    pub fn submit(&mut self, report: &Report, pass: &FormPass) -> bool {
        self.submit_count = self.submit_count.saturating_add(1);
        if self.submitting {
            return false;
        }
        self.form_error = report.form_error().cloned();
        self.form_error_source = FormErrorSource::Rules;
        self.fields.values_mut().for_each(FieldState::reveal);
        let valid = self.is_valid();
        if !valid && self.form_error.is_none() && self.hidden_errors(&pass.shown) {
            self.form_error = Some(ValidationError::localized(i18n::msg::FORM_HIDDEN_ERRORS));
            self.form_error_source = FormErrorSource::Hidden;
        }
        self.submitting = valid;
        valid
    }

    fn hidden_errors(&self, seen: &[FieldId]) -> bool {
        self.fields
            .iter()
            .any(|(id, f)| !seen.contains(id) && (f.error.is_some() || f.pending))
    }

    /// Clears the meta state of every field and the submission; the app resets its own value.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Applies a validation `report` after a UI `pass`: keeps the fields the rules check or the pass showed or
    /// filtered out, stores the rule results, and updates the shown error of each refreshed field and of every
    /// field showing a rule error, so a fix elsewhere (a cross-field rule) clears it.
    pub fn sync(&mut self, report: &Report, pass: &FormPass) {
        let FormPass {
            shown: seen,
            filtered,
            refreshed,
        } = pass;
        let checked = report.checked();
        self.fields.retain(|id, f| {
            seen.contains(id)
                || filtered.contains(id)
                || checked.iter().any(|p| p.id() == *id)
                || f.external
                || f.pending
        });
        for path in checked {
            self.fields.entry(path.id()).or_default().path = Some(path.clone());
        }
        for (id, f) in &mut self.fields {
            f.latest = report.error(*id).cloned();
            let live = f.touched && f.error.is_some() && !f.external;
            if !f.pending && !f.external && (live || refreshed.contains(id)) {
                f.error.clone_from(&f.latest);
            }
        }
        match self.form_error_source {
            FormErrorSource::Rules if self.form_error.is_some() => self.form_error = report.form_error().cloned(),
            FormErrorSource::Hidden if !self.hidden_errors(seen) => self.form_error = None,
            _ => {}
        }
    }
}

/// Fields one UI pass of a form showed, left out by a filter, or asked to refresh their shown error; the input of
/// [`FormState::sync`] and [`FormState::submit`].
#[derive(Clone, Debug, Default)]
pub struct FormPass {
    shown: Vec<FieldId>,
    filtered: Vec<FieldId>,
    refreshed: Vec<FieldId>,
}

impl FormPass {
    /// Records `path` as shown; `false` when it was shown already this pass.
    pub fn show(&mut self, path: &FieldPath) -> bool {
        let id = path.id();
        let first = !self.shown.contains(&id);
        if first {
            self.shown.push(id);
        }
        first
    }

    /// Records `path` as left out by a filter: kept, and hidden to the form error.
    pub fn filter(&mut self, path: &FieldPath) {
        self.filtered.push(path.id());
    }

    /// Updates the shown error of `path` on [`FormState::sync`] (an edit or blur under its [`ValidateOn`]).
    pub fn refresh(&mut self, path: &FieldPath) {
        self.refreshed.push(path.id());
    }
}

/// Failed submission, attached to a field or to the form.
#[derive(Clone, Debug, PartialEq)]
pub struct SubmitError {
    field: Option<FieldId>,
    error: ValidationError,
}

impl SubmitError {
    /// Error shown on the field `field`.
    pub fn on_field(field: impl Into<FieldId>, error: ValidationError) -> Self {
        Self {
            field: Some(field.into()),
            error,
        }
    }

    /// Error shown on the form.
    pub fn on_form(error: ValidationError) -> Self {
        Self { field: None, error }
    }

    /// Shows on the field `field`; `false` for a form error.
    pub fn targets(&self, field: impl Into<FieldId>) -> bool {
        self.field == Some(field.into())
    }

    /// What failed.
    pub fn error(&self) -> &ValidationError {
        &self.error
    }
}

/// Salt an item of a [`ListKey::keyed`](super::ListKey::keyed) list keeps its state by, from a value unique in
/// the list.
pub fn item_salt(key: impl AsSalt) -> Salt {
    Salt::new(key)
}

/// Edit gesture steps of a form pass, e.g. to group undo records: typing in one field until it loses focus, or a
/// drag until release, is one gesture; a pick or a step is one on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditGesture {
    /// First change since the last gesture ended.
    pub began: bool,
    /// Focus left, a pick, a release, or another field began one.
    pub ended: bool,
}

impl std::ops::BitOrAssign for EditGesture {
    fn bitor_assign(&mut self, rhs: Self) {
        self.began |= rhs.began;
        self.ended |= rhs.ended;
    }
}

/// One user edit of a form pass.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormEdit {
    /// Value of the field at this path changed.
    Field(FieldPath),
    /// [`Action`](super::Action) field at this path clicked.
    Activated(FieldPath),
    /// Value at this path replaced as a whole, e.g. a list set by a button.
    Replaced(FieldPath),
    /// Item inserted at `index` of the list at `list`.
    Inserted {
        /// Path of the list.
        list: FieldPath,
        /// Index of the new item.
        index: usize,
    },
    /// Item at `index` of the list at `list` removed.
    Removed {
        /// Path of the list.
        list: FieldPath,
        /// Index the item had.
        index: usize,
    },
    /// Item at `from` of the list at `list` moved to `to`.
    Moved {
        /// Path of the list.
        list: FieldPath,
        /// Index the item had.
        from: usize,
        /// Index it has now.
        to: usize,
    },
}
