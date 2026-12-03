use super::{Choices, FieldKind, FieldValue, Label, NumberOptions, TextOptions, ValidateOn};
use crate::range::{RangeModel, ScrubRate};

/// Presentation of one field of type `V` shown as kind `Kd`: label, help text, when its shown error updates, and the
/// options of its kind. Its rules live on the [`FormModel`](super::FormModel).
#[must_use]
pub struct FieldSpec<V: FieldValue, Kd: FieldKind<V> = <V as super::FieldInput>::Kind> {
    label: Label,
    supporting: Option<Label>,
    validate_on: ValidateOn,
    disabled: bool,
    commit_on_submit: bool,
    options: Kd::Options,
}

impl<V: FieldValue, Kd: FieldKind<V>> Clone for FieldSpec<V, Kd>
where
    Kd::Options: Clone,
{
    fn clone(&self) -> Self {
        Self {
            label: self.label.clone(),
            supporting: self.supporting.clone(),
            validate_on: self.validate_on,
            disabled: self.disabled,
            commit_on_submit: self.commit_on_submit,
            options: self.options.clone(),
        }
    }
}

impl<V: FieldValue, Kd: FieldKind<V>> std::fmt::Debug for FieldSpec<V, Kd>
where
    Kd::Options: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FieldSpec")
            .field("label", &self.label)
            .field("supporting", &self.supporting)
            .field("validate_on", &self.validate_on)
            .field("disabled", &self.disabled)
            .field("commit_on_submit", &self.commit_on_submit)
            .field("options", &self.options)
            .finish()
    }
}

impl<V: FieldValue, Kd: FieldKind<V>> FieldSpec<V, Kd> {
    /// `label` is the visible, accessible name.
    pub fn new(label: impl Into<Label>) -> Self {
        Self {
            label: label.into(),
            supporting: None,
            validate_on: ValidateOn::default(),
            disabled: false,
            commit_on_submit: false,
            options: Kd::Options::default(),
        }
    }

    /// Visible text; also the accessible name.
    pub fn label(&self) -> &Label {
        &self.label
    }

    /// Value of [`Self::supporting`].
    pub fn supporting_label(&self) -> Option<&Label> {
        self.supporting.as_ref()
    }

    /// Value of [`Self::validate_on`].
    pub fn validates_on(&self) -> ValidateOn {
        self.validate_on
    }

    /// Value of [`Self::disabled`].
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Value of [`Self::commit_on_submit`].
    pub fn commits_on_submit(&self) -> bool {
        self.commit_on_submit
    }

    /// Options of the field's kind.
    pub fn options(&self) -> &Kd::Options {
        &self.options
    }

    /// Replaces the kind's options, e.g. an app kind's own `Options` type.
    pub fn with_options(mut self, options: Kd::Options) -> Self {
        self.options = options;
        self
    }

    /// Helper text shown with the field.
    pub fn supporting(mut self, supporting: impl Into<Label>) -> Self {
        self.supporting = Some(supporting.into());
        self
    }

    /// Defaults to [`ValidateOn::Blur`].
    pub fn validate_on(mut self, validate_on: ValidateOn) -> Self {
        self.validate_on = validate_on;
        self
    }

    /// Greys out the input and ignores edits; default `false`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Typed text reaches the value, and reports one edit, on Enter or focus loss instead of per keystroke; Escape
    /// restores it. Kinds without typing ignore it. Default `false`.
    pub fn commit_on_submit(mut self, commit_on_submit: bool) -> Self {
        self.commit_on_submit = commit_on_submit;
        self
    }
}

impl<V: FieldValue, Kd: FieldKind<V, Options = TextOptions>> FieldSpec<V, Kd> {
    /// Masked input (passwords); default `false`.
    pub fn masked(mut self, masked: bool) -> Self {
        self.options.masked = masked;
        self
    }

    /// Visible text lines; more than one makes Enter insert a newline instead of submitting. Default 1.
    pub fn rows(mut self, rows: usize) -> Self {
        self.options.rows = rows.max(1);
        self
    }

    /// Shown while empty.
    pub fn placeholder(mut self, placeholder: impl Into<Label>) -> Self {
        self.options.placeholder = Some(placeholder.into());
        self
    }
}

impl<V: FieldValue, T, Kd: FieldKind<V, Options = Choices<T>>> FieldSpec<V, Kd> {
    /// `(value, label)` options in display order.
    pub fn choices<L: Into<Label>>(mut self, items: impl IntoIterator<Item = (T, L)>) -> Self {
        self.options = items.into_iter().collect();
        self
    }
}

impl<V: FieldValue, Kd: FieldKind<V, Options = NumberOptions>> FieldSpec<V, Kd> {
    /// Bounds, scale and step of the number.
    pub fn range(mut self, range: impl Into<RangeModel>) -> Self {
        self.options.range = Some(range.into());
        self
    }

    /// Value grid over [`Self::range`]; a `step` that is not finite and > 0 is ignored.
    pub fn step(mut self, step: f64) -> Self {
        self.options.step = crate::sanitize::finite(step, "FieldSpec step");
        self
    }

    /// Arrow and spin step over [`Self::range`], e.g. 5 on a step-1 grid; one that is not finite and > 0 is
    /// ignored.
    pub fn increment(mut self, increment: f64) -> Self {
        self.options.increment = crate::sanitize::finite(increment, "FieldSpec increment");
        self
    }

    /// Dragging the input scrubs the value at `rate`, where the kit's number input supports it.
    pub fn scrub(mut self, rate: ScrubRate) -> Self {
        self.options.scrub = Some(rate);
        self
    }

    /// Fraction digits shown and kept, over [`Self::range`].
    pub fn decimals(mut self, decimals: u8) -> Self {
        self.options.decimals = Some(decimals);
        self
    }

    /// Unit text after the value, e.g. `mm`.
    pub fn suffix(mut self, suffix: impl Into<Label>) -> Self {
        self.options.suffix = Some(suffix.into());
        self
    }
}

/// Form value with generated keys, implemented by `#[derive(Form)]`.
pub trait FormKeys {
    /// `<Type>FormKeys` struct, one key per field.
    type Keys;

    /// Keys of the fields.
    const KEYS: Self::Keys;
}
