use egui::Id;

use super::{
    Cell, Container, FieldInput, FieldKey, FieldKind, FieldPath, FieldState, FormEdit, FormModel, FormRow, FormState,
    KeyName, Label, LabelSlot, ListKey, NestedKey, NumberOptions, Placement, Report, TextOptions, ValidateOn,
    ValidationError, input::Choices,
};
use crate::{
    range::RangeModel,
    semantic::{KeySalt, KeyedSalt, StableId},
    widget::MineralUi,
};

/// Presentation of one field of type `V` shown as kind `Kd`: label, help text, when its shown error updates, and the
/// options of its kind. Its rules live on the [`FormModel`].
#[must_use]
pub struct FieldSpec<V: FieldInput, Kd: FieldKind<V> = <V as FieldInput>::Kind> {
    label: Label,
    supporting: Option<Label>,
    validate_on: ValidateOn,
    disabled: bool,
    commit_on_submit: bool,
    options: Kd::Options,
}

impl<V: FieldInput, Kd: FieldKind<V>> Clone for FieldSpec<V, Kd>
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

impl<V: FieldInput, Kd: FieldKind<V>> std::fmt::Debug for FieldSpec<V, Kd>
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

impl<V: FieldInput, Kd: FieldKind<V>> FieldSpec<V, Kd> {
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

impl<V: FieldInput, Kd: FieldKind<V, Options = TextOptions>> FieldSpec<V, Kd> {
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

impl<V: FieldInput, T, Kd: FieldKind<V, Options = Choices<T>>> FieldSpec<V, Kd> {
    /// `(value, label)` options in display order.
    pub fn choices<L: Into<Label>>(mut self, items: impl IntoIterator<Item = (T, L)>) -> Self {
        self.options = Choices(items.into_iter().map(|(v, l)| (v, l.into())).collect());
        self
    }
}

impl<V: FieldInput, Kd: FieldKind<V, Options = NumberOptions>> FieldSpec<V, Kd> {
    /// Bounds, scale and step of the number.
    pub fn range(mut self, range: impl Into<RangeModel>) -> Self {
        self.options.range = Some(range.into());
        self
    }

    /// Value grid over [`Self::range`]; a `step` that is not finite and > 0 is ignored.
    pub fn step(mut self, step: f64) -> Self {
        self.options.step = crate::kit::sanitize::finite(step, "FieldSpec step");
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

/// Per-field handle for stylekit widgets: the bound value, its spec with resolved texts, and edit, blur and Enter
/// reports.
pub struct FieldCtx<'a, V: FieldInput, Kd: FieldKind<V> = <V as FieldInput>::Kind> {
    salt: KeyedSalt,
    spec: &'a FieldSpec<V, Kd>,
    label: &'a str,
    supporting: Option<&'a str>,
    value: &'a mut V,
    state: &'a mut FieldState,
    required: bool,
    mixed: bool,
    refresh: bool,
    changed: bool,
    submit: bool,
    slot: LabelSlot,
}

impl<V: FieldInput, Kd: FieldKind<V>> std::fmt::Debug for FieldCtx<'_, V, Kd> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FieldCtx").finish_non_exhaustive()
    }
}

impl<'a, V: FieldInput, Kd: FieldKind<V>> FieldCtx<'a, V, Kd> {
    /// Widget salt of the field: the form salt joined with the field path.
    pub fn salt(&self) -> KeyedSalt {
        self.salt.clone()
    }

    /// Declaration of the field.
    pub fn spec(&self) -> &'a FieldSpec<V, Kd> {
        self.spec
    }

    /// Label in the active locale.
    pub fn label(&self) -> &'a str {
        self.label
    }

    /// Helper text in the active locale.
    pub fn supporting(&self) -> Option<&'a str> {
        self.supporting
    }

    /// Model rules call [`FieldCheck::required`](super::FieldCheck::required) on this field; kits mark the label.
    pub fn required(&self) -> bool {
        self.required
    }

    /// [`FieldSpec::disabled`]: kits grey out the input.
    pub fn disabled(&self) -> bool {
        self.spec.disabled
    }

    /// Listed in [`Form::mixed`](struct@super::Form): kits show the input blank or indeterminate until an edit
    /// sets one value.
    pub fn mixed(&self) -> bool {
        self.mixed
    }

    /// "Mixed" in the active locale while [`Self::mixed`], for an input's placeholder.
    pub fn mixed_hint(&self, i18n: &crate::i18n::I18n) -> Option<String> {
        self.mixed.then(|| i18n.tr(crate::i18n::msg::FORM_MIXED))
    }

    /// Where the field shows its label; [`LabelSlot::Own`] outside a [`Placement`].
    pub fn label_slot(&self) -> LabelSlot {
        self.slot
    }

    /// Bound value; call [`Self::changed`] after an edit.
    pub fn value(&mut self) -> &mut V {
        self.value
    }

    /// `render` on the bound value, or on `blank()` while [`Self::mixed`] so the input shows no value; `render`
    /// returns whether it changed the value, and a changed `blank()` becomes the bound value.
    pub fn with_value<R>(&mut self, blank: impl FnOnce() -> V, render: impl FnOnce(&mut V) -> (R, bool)) -> (R, bool) {
        if !self.mixed {
            return render(self.value);
        }
        let mut stand_in = blank();
        let (r, changed) = render(&mut stand_in);
        if changed {
            *self.value = stand_in;
        }
        (r, changed)
    }

    /// Call after an edit: marks dirty and drops a server error, which the edit answers; the shown error updates
    /// under [`ValidateOn::Change`]. A shown rule error follows the rules under every mode, so it clears on the
    /// edit that fixes it.
    pub fn changed(&mut self) {
        self.state.dirty = true;
        self.changed = true;
        if self.state.external {
            self.state.external = false;
            self.state.error = None;
        }
        if self.spec.validate_on == ValidateOn::Change {
            self.refresh = true;
        }
    }

    /// Call on focus loss: marks touched; the shown error updates unless [`ValidateOn::Submit`].
    pub fn blurred(&mut self) {
        self.state.touched = true;
        if self.spec.validate_on != ValidateOn::Submit {
            self.refresh = true;
        }
    }

    /// Edit and focus loss in one: pickers and checkboxes have no blur step, so a pick shows its error at once.
    pub fn committed(&mut self) {
        self.changed();
        self.blurred();
    }

    /// Call when Enter in a single-line input asks the form to submit.
    pub fn submit(&mut self) {
        self.submit = true;
    }

    /// Error to display: only after the field was touched or a submit was attempted.
    pub fn visible_error(&self) -> Option<&ValidationError> {
        self.state.error.as_ref().filter(|_| self.state.touched)
    }
}

/// Stylekit widget of kind `Kd` for value `V`, implemented on the stylekit for each pair it renders.
pub trait FieldWidget<Kd: FieldKind<V>, V: FieldInput>: Sized {
    /// Options of one placement of the field, e.g. an icon, set with [`FormUi::show_with`]; `()` for none.
    type Props: Default;

    /// Shows the input in `ui` dressed by `props` and reports edits through `field`.
    fn show(ui: &mut MineralUi<'_, Self>, field: &mut FieldCtx<'_, V, Kd>, props: &Self::Props) -> egui::Response;
}

/// [`FieldWidget::show`] with default props, e.g. a [`DynTable`](super::DynTable) entry.
pub fn show_field<K: FieldWidget<Kd, V>, Kd: FieldKind<V>, V: FieldInput>(
    ui: &mut MineralUi<'_, K>,
    field: &mut FieldCtx<'_, V, Kd>,
) -> egui::Response {
    K::show(ui, field, &K::Props::default())
}

/// One item of a [`FormUi::list`]: its place and the change it asks for, applied after the loop.
#[derive(Debug)]
pub struct ListItem {
    index: usize,
    len: usize,
    op: Option<ListOp>,
}

#[derive(Clone, Copy, Debug)]
enum ListOp {
    Remove,
    Move(usize),
}

impl ListItem {
    /// Index of the item this pass.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Items in the list this pass.
    pub fn count(&self) -> usize {
        self.len
    }

    /// Removes the item after the loop.
    pub fn remove(&mut self) {
        self.op = Some(ListOp::Remove);
    }

    /// Moves the item to `index` (clamped to the list) after the loop; the last request of an item wins.
    pub fn move_to(&mut self, index: usize) {
        self.op = Some(ListOp::Move(index.min(self.len.saturating_sub(1))));
    }
}

/// Form chrome of a stylekit besides its [`FieldWidget`]s.
pub trait FormKit: Sized {
    /// Heading of a form section with the agent `key`, e.g. from [`FormUi::section`].
    fn section(ui: &mut MineralUi<'_, Self>, key: StableId, title: &str) -> egui::Response;

    /// Form-level `error` ([`FormUi::form_error`]); kits derive its salt from `form_salt`.
    fn form_error(ui: &mut MineralUi<'_, Self>, form_salt: &KeyedSalt, error: &str) -> egui::Response;

    /// Submit control ([`FormUi::submit`]); a click submits.
    fn submit(ui: &mut MineralUi<'_, Self>, control: &SubmitControl<'_>) -> egui::Response;

    /// Line between list items or form parts ([`FormUi::divider`]).
    fn divider(ui: &mut MineralUi<'_, Self>) -> egui::Response;

    /// Button of `control` keyed `salt` ([`FormUi::list_control`]); a click applies it.
    fn list_control(ui: &mut MineralUi<'_, Self>, salt: KeyedSalt, control: ListControl<'_>) -> egui::Response;
}

/// List change a [`FormKit::list_control`] button applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListControl<'a> {
    /// Appends an item; the button text.
    Add(&'a str),
    /// Removes the item.
    Remove,
    /// Moves the item one up.
    MoveUp,
    /// Moves the item one down.
    MoveDown,
}

/// Form value with generated keys, implemented by `#[derive(Form)]`: [`keys_of`] reaches them from a [`FormUi`].
pub trait FormKeys {
    /// `<Type>FormKeys` struct, one key per field.
    type Keys;

    /// Keys of the fields.
    const KEYS: Self::Keys;
}

/// Keys of the value `f` places, without naming its type (for generated layout code).
pub fn keys_of<K, T: FormKeys>(_: &FormUi<'_, '_, '_, K, T>) -> T::Keys {
    T::KEYS
}

/// Submit control of a form for [`FormKit::submit`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SubmitControl<'a> {
    /// Form salt; kits derive the control's salt with [`KeyedSalt::child`].
    pub form_salt: &'a KeyedSalt,
    /// [`Form::submit_label`](struct@super::Form); kits fall back to their own.
    pub label: Option<&'a str>,
    /// `false` while a submission is in flight.
    pub enabled: bool,
}

/// Declared fields of a form value, rendered in order by [`FormUi::rest`]; implemented by `#[derive(Form)]`,
/// [`DynForm`](super::DynForm), app derives or by hand. Indices are the [`FieldKey`] indices, `0..field_count`.
pub trait FormFields<K>: FormModel {
    /// Number of declared fields.
    fn field_count(&self) -> usize;

    /// Shows the field declared at `index` through `f`.
    fn show_index(f: &mut FormUi<'_, '_, '_, K, Self>, index: usize);
}

// What a reborrowed pass collected.
struct Collected {
    seen: Vec<Id>,
    refreshed: Vec<Id>,
    filtered: Vec<Id>,
    edits: Vec<FormEdit>,
    submit: bool,
    control: Option<bool>,
}

// Form state of one pass, apart from the `Ui` the fields go in.
pub(super) struct Pass<'a, K> {
    pub(super) salt: &'a KeyedSalt,
    pub(super) state: &'a mut FormState,
    pub(super) report: &'a Report,
    pub(super) seen: Vec<Id>,
    pub(super) refreshed: Vec<Id>,
    // Shown fields a `FormUi::filtered` left out: kept, but hidden to the form error.
    pub(super) filtered: Vec<Id>,
    pub(super) edits: Vec<FormEdit>,
    pub(super) mixed: &'a [FieldPath],
    pub(super) filter: Option<&'a mut dyn FnMut(&str) -> bool>,
    // Enter in a field asked to submit.
    pub(super) submit: bool,
    // A submit control was placed, and whether it was clicked.
    pub(super) control: Option<bool>,
    pub(super) controls: &'a FormControls,
    pub(super) placement: Option<&'a mut dyn Placement<K>>,
    // Cell of the next placed child.
    pub(super) cell: Cell,
}

// Form options the submit control and error read.
pub(super) struct FormControls {
    pub(super) submit: bool,
    pub(super) label: Option<String>,
}

impl<'a, K> Pass<'a, K> {
    pub(super) fn new(
        salt: &'a KeyedSalt,
        state: &'a mut FormState,
        report: &'a Report,
        mixed: &'a [FieldPath],
        controls: &'a FormControls,
    ) -> Self {
        Self {
            control: None,
            controls,
            salt,
            state,
            report,
            seen: Vec::new(),
            refreshed: Vec::new(),
            filtered: Vec::new(),
            edits: Vec::new(),
            mixed,
            filter: None,
            submit: false,
            placement: None,
            cell: Cell::new(),
        }
    }

    // Same pass with `filter` and `placement` instead of the outer ones where given; `finish` and `absorb` hand
    // the results back.
    fn reborrow<'b>(
        &'b mut self,
        filter: Option<&'b mut dyn FnMut(&str) -> bool>,
        placement: Option<&'b mut dyn Placement<K>>,
    ) -> Pass<'b, K> {
        let filter = match filter {
            Some(f) => Some(f),
            None => self.filter.as_deref_mut().map(|f| f as &mut dyn FnMut(&str) -> bool),
        };
        let placement = match placement {
            Some(p) => Some(p),
            None => self.placement.as_deref_mut().map(|p| p as &mut dyn Placement<K>),
        };
        Pass {
            salt: self.salt,
            state: &mut *self.state,
            report: self.report,
            seen: std::mem::take(&mut self.seen),
            refreshed: std::mem::take(&mut self.refreshed),
            filtered: std::mem::take(&mut self.filtered),
            edits: std::mem::take(&mut self.edits),
            mixed: self.mixed,
            filter,
            submit: false,
            control: None,
            controls: self.controls,
            placement,
            cell: Cell::new(),
        }
    }

    fn finish(self) -> Collected {
        Collected {
            seen: self.seen,
            refreshed: self.refreshed,
            filtered: self.filtered,
            edits: self.edits,
            submit: self.submit,
            control: self.control,
        }
    }

    fn absorb(&mut self, c: Collected) {
        self.seen = c.seen;
        self.refreshed = c.refreshed;
        self.filtered = c.filtered;
        self.edits = c.edits;
        self.submit |= c.submit;
        if let Some(clicked) = c.control {
            self.control = Some(self.control.unwrap_or(false) | clicked);
        }
    }

    // Through the placement, with the pending cell.
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> egui::Response,
    ) -> egui::Response {
        let cell = std::mem::take(&mut self.cell);
        match self.placement.as_deref_mut() {
            Some(p) => p.place(ui, row, cell, Box::new(render)),
            None => render(ui, LabelSlot::Own),
        }
    }

    fn list_edit(&mut self, list: &FieldPath, edit: FormEdit) {
        self.state.field_mut(list).dirty = true;
        self.edits.push(edit);
    }

    // Response of a field not shown; drops the pending cell.
    fn hidden(&mut self, ui: &mut MineralUi<'_, K>, path: &FieldPath) -> egui::Response {
        self.cell = Cell::new();
        let id = super::field_id(&self.salt.join(path.salt()));
        ui.interact(egui::Rect::NOTHING, id, egui::Sense::hover())
    }

    pub(super) fn field<V: FieldInput, Kd: FieldKind<V>>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        path: &FieldPath,
        spec: &FieldSpec<V, Kd>,
        value: &mut V,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        let id = path.id();
        if self.seen.contains(&id) {
            crate::kit::sanitize::report(format_args!("form field {path:?} shown twice in one pass"));
        }
        let i18n = ui.i18n();
        let label = spec.label().text(i18n);
        if self.filter.as_mut().is_some_and(|keep| !keep(&label)) {
            self.filtered.push(id);
            return self.hidden(ui, path);
        }
        self.seen.push(id);
        let supporting = spec.supporting_label().and_then(|l| l.optional(i18n));
        let required = self.report.required_id(id);
        let cell = std::mem::take(&mut self.cell);
        let state = self.state.fields.entry(id).or_default();
        state.path = Some(path.clone());
        let mut ctx = FieldCtx {
            salt: self.salt.join(path.salt()),
            spec,
            label: &label,
            supporting: supporting.as_deref(),
            value,
            state,
            required,
            mixed: self.mixed.contains(path),
            refresh: false,
            changed: false,
            submit: false,
            slot: LabelSlot::Own,
        };
        let row = FormRow::Field {
            label: &label,
            required,
        };
        let response = match self.placement.as_deref_mut() {
            Some(p) => p.place(
                ui,
                row,
                cell,
                Box::new(|ui, slot| {
                    ctx.slot = slot;
                    render(ui, &mut ctx)
                }),
            ),
            None => render(ui, &mut ctx),
        };
        if ctx.refresh {
            self.refreshed.push(id);
        }
        if ctx.changed {
            self.edits.push(FormEdit::Field(path.clone()));
        }
        self.submit |= ctx.submit;
        response
    }
}

/// Places the fields of a form value `T` (the whole form, or a nested value or list item of it) and the content
/// between them, in the current [`Container`].
pub struct FormUi<'f, 's, 'a, K, T> {
    pub(super) ui: &'f mut MineralUi<'s, K>,
    pub(super) pass: &'f mut Pass<'a, K>,
    pub(super) value: &'f mut T,
    pub(super) prefix: Option<FieldPath>,
    pub(super) placed: Vec<usize>,
}

crate::kit::opaque_debug!(FormUi<'_, '_, '_, K, T>);

impl<'s, 'a, K, T> FormUi<'_, 's, 'a, K, T> {
    /// Ui the fields are placed in, for content outside the container's placement.
    pub fn ui(&mut self) -> &mut MineralUi<'s, K> {
        self.ui
    }

    /// Form salt; field widgets derive their salts from it.
    pub fn form_salt(&self) -> &KeyedSalt {
        self.pass.salt
    }

    /// Rule results of the value at the start of this pass.
    pub fn report(&self) -> &Report {
        self.pass.report
    }

    /// Value these fields edit.
    pub fn value(&self) -> &T {
        self.value
    }

    /// Value these fields edit; edits through it are code edits, not user edits.
    pub fn value_mut(&mut self) -> &mut T {
        self.value
    }

    /// [`Self::ui`] and [`Self::value_mut`] at once, e.g. for app content that reads the value.
    pub fn split(&mut self) -> (&mut MineralUi<'s, K>, &mut T) {
        (self.ui, self.value)
    }

    /// Salt of content named `part` at this value: the form salt, the value's path and `part`, so list items get
    /// their own.
    pub fn salt(&self, part: impl KeySalt + egui::AsIdSalt) -> KeyedSalt {
        match &self.prefix {
            Some(p) => self.pass.salt.join(p.salt()).child(part),
            None => self.pass.salt.child(part),
        }
    }

    /// Path of the value these fields edit; `None` at the form root.
    pub fn prefix(&self) -> Option<&FieldPath> {
        self.prefix.as_ref()
    }

    fn path(&self, key: impl KeyName) -> FieldPath {
        FieldPath::under(self.prefix.as_ref(), key.name())
    }

    pub(super) fn mark(&mut self, key: impl KeyName) {
        self.mark_index(key.index());
    }

    pub(super) fn mark_index(&mut self, index: usize) {
        if !self.placed.contains(&index) {
            self.placed.push(index);
        }
    }

    /// Sizes the next child this places (field, content or container) in its container.
    pub fn cell(&mut self, cell: Cell) -> &mut Self {
        self.pass.cell = cell;
        self
    }

    /// Field `key` in the kit widget of its kind.
    pub fn show<V: FieldInput, Kd: FieldKind<V>>(&mut self, key: FieldKey<T, V, Kd>) -> egui::Response
    where
        K: FieldWidget<Kd, V>,
    {
        self.custom(key, show_field)
    }

    /// Field `key` in the kit widget of its kind, dressed by the props `props` sets, e.g. `|p| p.icon_before(..)`.
    pub fn show_with<V: FieldInput, Kd: FieldKind<V>>(
        &mut self,
        key: FieldKey<T, V, Kd>,
        props: impl FnOnce(<K as FieldWidget<Kd, V>>::Props) -> <K as FieldWidget<Kd, V>>::Props,
    ) -> egui::Response
    where
        K: FieldWidget<Kd, V>,
    {
        let props = props(Default::default());
        self.custom(key, |ui, f| K::show(ui, f, &props))
    }

    /// Field `key` in a widget `render` draws, e.g. a kit widget variant or an app control.
    pub fn custom<V: FieldInput, Kd: FieldKind<V>>(
        &mut self,
        key: FieldKey<T, V, Kd>,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        self.mark(key);
        let path = self.path(key);
        if !key.is_visible(self.value) {
            return self.pass.hidden(self.ui, &path);
        }
        let spec = key.spec(self.value);
        self.pass.field(self.ui, &path, &spec, key.get_mut(self.value), render)
    }

    /// Field at the absolute `path` bound to `value` outside the declared fields, e.g. an enum variant's data or app
    /// state (build it from [`Self::prefix`] inside [`Self::nested`] and [`Self::list`]); the rules see it only when
    /// they check the same path.
    pub fn bind<V: FieldInput, Kd: FieldKind<V>>(
        &mut self,
        path: impl Into<FieldPath>,
        spec: &FieldSpec<V, Kd>,
        value: &mut V,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        self.pass.field(self.ui, &path.into(), spec, value, render)
    }

    /// Fields of the nested value of `key`; `None` while hidden ([`NestedKey::show_if`]).
    pub fn nested<U, R>(
        &mut self,
        key: NestedKey<T, U>,
        add: impl FnOnce(&mut FormUi<'_, 's, 'a, K, U>) -> R,
    ) -> Option<R> {
        self.mark(key);
        if !key.is_visible(self.value) {
            return None;
        }
        let prefix = Some(self.path(key));
        Some(add(&mut FormUi {
            ui: &mut *self.ui,
            pass: &mut *self.pass,
            value: key.get_mut(self.value),
            prefix,
            placed: Vec::new(),
        }))
    }

    /// Fields of each item of list `key`; `item` removes or moves it after the loop, reported as
    /// [`FormEdit`]s. None while hidden ([`ListKey::show_if`]).
    pub fn list<U>(&mut self, key: ListKey<T, U>, mut add: impl FnMut(&mut FormUi<'_, 's, 'a, K, U>, &mut ListItem)) {
        self.mark(key);
        if !key.is_visible(self.value) {
            return;
        }
        let path = self.path(key);
        let items = key.get_mut(self.value);
        let len = items.len();
        let mut ops = Vec::new();
        for (index, value) in items.iter_mut().enumerate() {
            let prefix = Some(key.item_under(&path, index, value));
            let mut item = ListItem { index, len, op: None };
            add(
                &mut FormUi {
                    ui: &mut *self.ui,
                    pass: &mut *self.pass,
                    value,
                    prefix,
                    placed: Vec::new(),
                },
                &mut item,
            );
            ops.extend(item.op.map(|op| (index, op)));
        }
        // Later items first, so earlier indices stay valid.
        for (index, op) in ops.into_iter().rev() {
            let edit = match op {
                ListOp::Remove if index < items.len() => {
                    items.remove(index);
                    FormEdit::Removed {
                        list: path.clone(),
                        index,
                    }
                }
                ListOp::Move(to) if index < items.len() && to < items.len() && to != index => {
                    let moved = items.remove(index);
                    items.insert(to, moved);
                    FormEdit::Moved {
                        list: path.clone(),
                        from: index,
                        to,
                    }
                }
                _ => continue,
            };
            self.pass.list_edit(&path, edit);
        }
    }

    /// Inserts `item` at `index` (clamped to the length) of list `key`, as a user edit
    /// ([`FormEdit::Inserted`]), e.g. from an add button.
    pub fn insert<U>(&mut self, key: ListKey<T, U>, index: usize, item: U) {
        let path = self.path(key);
        let items = key.get_mut(self.value);
        let index = index.min(items.len());
        items.insert(index, item);
        self.pass.list_edit(
            &path,
            FormEdit::Inserted {
                list: path.clone(),
                index,
            },
        );
    }

    /// Every declared field not placed yet, in declaration order; nested values and lists show all their fields.
    pub fn rest(&mut self)
    where
        T: FormFields<K>,
    {
        for i in 0..self.value.field_count() {
            if !self.placed.contains(&i) {
                T::show_index(self, i);
            }
        }
    }

    /// Places `container` as one child and the children `add` places inside it, e.g. a [`Row`](super::Row) or a kit form
    /// grid; fields keep their state.
    pub fn within(
        &mut self,
        container: impl Container<K>,
        add: impl FnOnce(&mut FormUi<'_, '_, '_, K, T>),
    ) -> egui::Response {
        self.place(FormRow::Full, |f, _| {
            let FormUi {
                ui,
                pass,
                value,
                prefix,
                placed,
            } = f;
            container.contain(ui, |ui, placement| {
                let mut inner = pass.reborrow(None, Some(placement));
                let mut f = FormUi {
                    ui,
                    pass: &mut inner,
                    value: &mut **value,
                    prefix: prefix.clone(),
                    placed: std::mem::take(&mut *placed),
                };
                add(&mut f);
                *placed = f.placed;
                let collected = inner.finish();
                pass.absorb(collected);
            })
        })
    }

    /// Shows only the fields whose label in the active locale `keep` accepts, e.g. a settings search, replacing an
    /// outer filter; hidden fields keep their state and rules, and [`Self::section`] headings are left out.
    pub fn filtered<R>(
        &mut self,
        keep: &mut dyn FnMut(&str) -> bool,
        add: impl FnOnce(&mut FormUi<'_, '_, '_, K, T>) -> R,
    ) -> R {
        let mut inner = self.pass.reborrow(Some(keep), None);
        let mut f = FormUi {
            ui: &mut *self.ui,
            pass: &mut inner,
            value: &mut *self.value,
            prefix: self.prefix.clone(),
            placed: std::mem::take(&mut self.placed),
        };
        let r = add(&mut f);
        self.placed = f.placed;
        let collected = inner.finish();
        self.pass.absorb(collected);
        r
    }

    /// Kit's submit control; a click, or Enter in a single-line field while one is placed, submits at the end
    /// of the pass. Left out under [`Form::submit_control`](struct@super::Form)`(false)`.
    pub fn submit(&mut self) -> Option<egui::Response>
    where
        K: FormKit,
    {
        if !self.pass.controls.submit {
            return None;
        }
        let control = SubmitControl {
            form_salt: self.pass.salt,
            label: self.pass.controls.label.as_deref(),
            enabled: !self.pass.state.submitting,
        };
        let r = self.pass.place(self.ui, FormRow::Full, |ui, _| K::submit(ui, &control));
        self.pass.control = Some(self.pass.control.unwrap_or(false) | r.clicked());
        Some(r)
    }

    /// Form-level error ([`FormState::form_error`]) in the kit's style; `None` without one.
    pub fn form_error(&mut self) -> Option<egui::Response>
    where
        K: FormKit,
    {
        let error = self.pass.state.form_error.as_ref()?.message(self.ui.i18n());
        let salt = self.pass.salt;
        Some(
            self.pass
                .place(self.ui, FormRow::Full, |ui, _| K::form_error(ui, salt, &error)),
        )
    }

    /// Kit's divider ([`FormKit::divider`]).
    pub fn divider(&mut self) -> egui::Response
    where
        K: FormKit,
    {
        self.pass.place(self.ui, FormRow::Full, |ui, _| K::divider(ui))
    }

    /// Kit's button of `control` keyed [`Self::salt`]`(part)`; the caller applies it on a click, e.g. through
    /// [`ListItem::remove`] or [`Self::insert`].
    pub fn list_control(&mut self, part: impl KeySalt + egui::AsIdSalt, control: ListControl<'_>) -> egui::Response
    where
        K: FormKit,
    {
        let salt = self.salt(part);
        self.pass
            .place(self.ui, FormRow::Full, |ui, _| K::list_control(ui, salt, control))
    }

    /// [`Self::form_error`] then [`Self::submit`], as a kit's `show` ends a form.
    pub fn footer(&mut self)
    where
        K: FormKit,
    {
        self.form_error();
        self.submit();
    }

    /// Heading of the fields that follow, keyed `<form salt>-<salt>`; left out inside [`Self::filtered`].
    pub fn section(&mut self, salt: impl KeySalt, title: impl Into<Label>) -> Option<egui::Response>
    where
        K: FormKit,
    {
        if self.pass.filter.is_some() {
            return None;
        }
        let key = StableId::of(self.form_salt(), salt);
        let title = title.into().text(self.ui.i18n());
        Some(
            self.pass
                .place(self.ui, FormRow::Section, |ui, _| K::section(ui, key, &title)),
        )
    }

    /// App content spanning the container that reads or edits the value; edits through it are code edits.
    pub fn content(&mut self, render: impl FnOnce(&mut MineralUi<'_, K>, &mut T) -> egui::Response) -> egui::Response {
        self.place(FormRow::Full, |f, _| {
            let (ui, value) = f.split();
            render(ui, value)
        })
    }

    /// Non-field `row` laid out by the container's placement, e.g. a heading or a widget; `add` shows it in a
    /// [`FormUi`] on the ui it gets, told where a [`FormRow::Field`] label goes.
    pub fn place(
        &mut self,
        row: FormRow<'_>,
        add: impl FnOnce(&mut FormUi<'_, '_, '_, K, T>, LabelSlot) -> egui::Response,
    ) -> egui::Response {
        let cell = std::mem::take(&mut self.pass.cell);
        let Some(placement) = self.pass.placement.take() else {
            return add(self, LabelSlot::Own);
        };
        let FormUi {
            ui,
            pass,
            value,
            prefix,
            placed,
        } = self;
        // Content of the child is not laid out by the outer placement.
        let r = placement.place(
            ui,
            row,
            cell,
            Box::new(|ui, slot| {
                let mut f = FormUi {
                    ui,
                    pass: &mut **pass,
                    value: &mut **value,
                    prefix: prefix.clone(),
                    placed: std::mem::take(&mut *placed),
                };
                let r = add(&mut f, slot);
                *placed = f.placed;
                r
            }),
        );
        self.pass.placement = Some(placement);
        r
    }
}
