use std::fmt;

use super::{
    Cell, Column, Container, EditGesture, FieldId, FieldInput, FieldKey, FieldKind, FieldPath, FieldSpec, FieldState,
    FieldValue, FormEdit, FormKeys, FormModel, FormPass, FormRow, FormState, KeyName, Label, LabelSlot, ListEdit,
    ListKey, NestedKey, OptionEdit, OptionalKey, Placement, Report, Row, ValidateOn, ValidationError, VariantKey,
    VisitField, VisitFields, VisitList, VisitNested, VisitOptional, VisitSection, VisitVariant,
};
use crate::{
    i18n::DirectionExt as _,
    semantic::{KeySalt, KeyedSalt, StableId},
    widget::MineralUi,
};

/// Per-field handle for stylekit widgets: the bound value, its spec with resolved texts, and edit, blur and Enter
/// reports.
pub struct FieldCtx<'a, V: FieldValue, Kd: FieldKind<V> = <V as FieldInput>::Kind> {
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
    // Focus left, a pick or a release ended the edit.
    ended: bool,
    activated: bool,
    submit: bool,
    pending: bool,
    draft: Option<V>,
    slot: LabelSlot,
    // Inside `FormUi::enabled(false, ..)`.
    group_disabled: bool,
}

impl<V: FieldValue, Kd: FieldKind<V>> std::fmt::Debug for FieldCtx<'_, V, Kd> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FieldCtx").finish_non_exhaustive()
    }
}

impl<'a, V: FieldValue, Kd: FieldKind<V>> FieldCtx<'a, V, Kd> {
    /// Widget salt of the field: the form salt joined with the field path, and the occurrence `n` from the second
    /// placement of the field in one pass on.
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

    /// [`FieldSpec::disabled`] or inside [`FormUi::enabled`]`(false, ..)`: kits grey out the input.
    pub fn disabled(&self) -> bool {
        self.group_disabled || self.spec.is_disabled()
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

    /// Bound value, read-only: edits go through [`Self::edit`].
    pub fn value(&self) -> &V {
        self.value
    }

    /// `render` on the bound value. The form sees a change itself ([`FieldKind::same`]): it marks the field dirty,
    /// drops a server error the edit answers and updates the shown error under [`ValidateOn::Change`]; a shown rule
    /// error follows the rules under every mode. `render` returns what else the input did, an [`Interaction`].
    pub fn edit<R>(&mut self, render: impl FnOnce(&mut V) -> (R, Interaction)) -> R {
        self.edit_inner(None::<fn() -> V>, render)
    }

    /// [`Self::edit`], rendering on `blank()` while [`Self::mixed`] so the input starts empty, e.g. text that typing
    /// would otherwise append to; a changed `blank()` becomes the bound value.
    pub fn edit_or_blank<R>(
        &mut self,
        blank: impl FnOnce() -> V,
        render: impl FnOnce(&mut V) -> (R, Interaction),
    ) -> R {
        self.edit_inner(Some(blank), render)
    }

    fn edit_inner<R>(
        &mut self,
        blank: Option<impl FnOnce() -> V>,
        render: impl FnOnce(&mut V) -> (R, Interaction),
    ) -> R {
        let blank = blank.filter(|_| self.mixed);
        let (r, edit, changed) = if let Some(blank) = blank {
            let before = blank();
            let mut stand_in = before.clone();
            let (r, edit) = render(&mut stand_in);
            let changed = !Kd::same(&stand_in, &before);
            if changed {
                *self.value = stand_in;
            }
            (r, edit, changed)
        } else {
            let before = self.value.clone();
            let (r, edit) = render(self.value);
            (r, edit, !Kd::same(self.value, &before))
        };
        if changed {
            self.state.edited();
            self.changed = true;
            if self.spec.validates_on() == ValidateOn::Change {
                self.refresh = true;
            }
        }
        if edit.blur || (changed && edit.commit) {
            self.ended = true;
            self.state.blurred();
            if self.spec.validates_on() != ValidateOn::Submit {
                self.refresh = true;
            }
        }
        self.submit |= edit.submit;
        self.pending |= edit.pending;
        self.activated |= edit.activate;
        r
    }

    /// Value of the input's draft not yet written to the field ([`FieldSpec::commit_on_submit`]), reported as the
    /// field's typed edit in [`FormResponse::pending`](super::FormResponse::pending); call it after [`Self::edit`].
    /// Inputs whose draft has no value yet (unparsed text) return [`Interaction::pending`] alone.
    pub fn pending_value(&mut self, draft: V) {
        self.pending = true;
        self.draft = Some(draft);
    }

    /// Error to display: only after the field was touched or a submit was attempted.
    pub fn visible_error(&self) -> Option<&ValidationError> {
        self.state.visible_error()
    }
}

/// What a field's input did in [`FieldCtx::edit`] besides changing the value, which the form sees itself.
#[must_use = "return it from the `FieldCtx::edit` closure"]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    commit: bool,
    blur: bool,
    submit: bool,
    pending: bool,
    activate: bool,
}

impl Interaction {
    /// Changes are typing: the field counts as touched only on [`Self::blur`].
    pub const fn typing() -> Self {
        Self {
            commit: false,
            blur: false,
            submit: false,
            pending: false,
            activate: false,
        }
    }

    /// Each change ends the edit at once, e.g. a pick or a toggle: it also touches the field.
    pub const fn commit() -> Self {
        Self {
            commit: true,
            ..Self::typing()
        }
    }

    /// For a draggable input from its `response`: typing while dragged, ending on release or focus loss; a click
    /// or key step commits.
    pub fn drag(response: &egui::Response) -> Self {
        let held = response.dragged() && !response.drag_stopped();
        let base = if held { Self::typing() } else { Self::commit() };
        base.blur(response.drag_stopped() || response.lost_focus())
    }

    /// For a pick or toggle input from its `response`: [`Self::commit`], touching the field on focus loss.
    pub fn pick(response: &egui::Response) -> Self {
        Self::commit().blur(response.lost_focus())
    }

    /// Focus left the input: touches the field.
    pub const fn blur(mut self, lost: bool) -> Self {
        self.blur |= lost;
        self
    }

    /// Click of a button field ([`Action`](super::Action)): an edit of the field that leaves the form clean.
    pub const fn activate(mut self, clicked: bool) -> Self {
        self.activate |= clicked;
        self
    }

    /// Enter in a single-line input asks the form to submit.
    pub const fn submit(mut self, asked: bool) -> Self {
        self.submit |= asked;
        self
    }

    /// Typed text not yet written to the value ([`FieldSpec::commit_on_submit`]) is held; read by the app as
    /// [`FormResponse::pending`](super::FormResponse::pending).
    pub const fn pending(mut self, holds: bool) -> Self {
        self.pending |= holds;
        self
    }
}

/// Stylekit widget of kind `Kd` for value `V`, implemented on the stylekit for each pair it renders.
pub trait FieldWidget<Kd: FieldKind<V>, V: FieldValue>: Sized {
    /// Options of one placement of the field, e.g. an icon, set with [`FormUi::show_with`]; `()` for none.
    type Props: Default;

    /// Shows the input in `ui` dressed by `props` and reports edits through `field`.
    fn show(ui: &mut MineralUi<'_, Self>, field: &mut FieldCtx<'_, V, Kd>, props: &Self::Props) -> egui::Response;

    /// Label drawn beside the control (a check box), not in a placement's label column
    /// ([`FormRow::Field::inline`]); default `false`.
    fn inline_label(_spec: &FieldSpec<V, Kd>) -> bool {
        false
    }
}

/// [`FieldWidget::show`] with default props, e.g. a [`DynTable`](super::DynTable) entry.
pub fn show_field<K: FieldWidget<Kd, V>, Kd: FieldKind<V>, V: FieldValue>(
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
    // `ListKey::sorted_by`: no moves.
    sorted: bool,
    op: Option<ListOp>,
    dragging: bool,
    dropped: bool,
}

#[derive(Clone, Copy, Debug)]
enum ListOp {
    Remove,
    Move(usize),
}

impl ListItem {
    /// Stored index of the item this pass, also in a [sorted](ListKey::sorted_by) list.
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

    /// Moves the item to `index` (clamped to the list) after the loop; the last request of an item wins. Nothing in
    /// a [sorted](ListKey::sorted_by) list.
    pub fn move_to(&mut self, index: usize) {
        if !self.sorted {
            self.op = Some(ListOp::Move(index.min(self.len.saturating_sub(1))));
        }
    }

    /// Makes `handle` (sensing drags) this item's drag handle: while it is dragged the list shows where the item
    /// lands, and a release there moves it ([`FormEdit::Moved`]).
    pub fn drag_handle(&mut self, handle: &egui::Response) {
        self.dragging |= handle.dragged() && !self.sorted;
        self.dropped |= handle.drag_stopped() && !self.sorted;
    }

    /// Places the kit item controls `controls` enables here: drag handle ([`ListControls::drag`]), move up and down
    /// ([`ListControls::reorder`]), remove ([`ListControls::remove`]); for item layouts of the app's own inside
    /// [`FormUi::list`]. A [sorted](ListKey::sorted_by) list places no drag handle or moves.
    pub fn controls<K: FormKitControls, U: FormModel, A>(
        &mut self,
        f: &mut FormUi<'_, '_, K, U>,
        controls: &ListControls<'_, A, K::Glyph>,
    ) {
        let i18n = f.ui.i18n();
        let looks = controls.looks.resolve(i18n, controls.add.as_ref().map(|(l, _)| l));
        if controls.drag && !self.sorted {
            let r = f.list_control("drag", looks.control(ListAction::Drag));
            let r =
                f.ui.interact(r.rect, r.id.with("mineral::list_drag"), egui::Sense::click_and_drag());
            self.drag_handle(&r.on_hover_cursor(egui::CursorIcon::Grab));
        }
        if controls.reorder && !self.sorted {
            // Edge moves grey out instead of leaving, so every row keeps its cells.
            let first = self.index == 0;
            if f.list_control("move-up", looks.control(ListAction::MoveUp).enabled(!first))
                .clicked()
                && !first
            {
                self.move_to(self.index.saturating_sub(1));
            }
            let last = self.index.saturating_add(1) >= self.len;
            if f.list_control("move-down", looks.control(ListAction::MoveDown).enabled(!last))
                .clicked()
                && !last
            {
                self.move_to(self.index.saturating_add(1));
            }
        }
        if controls.remove && f.list_control("remove", looks.control(ListAction::Remove)).clicked() {
            self.remove();
        }
    }
}

// Where a dragged item lands: its index after the move and the y of the line between the items it lands at.
fn drop_target(rows: &[egui::Rect], from: usize, y: f32) -> Option<(usize, f32)> {
    let others: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(i, r)| *i != from && r.is_positive())
        .map(|(_, r)| *r)
        .collect();
    let to = others.iter().filter(|r| r.center().y < y).count();
    let line = match to.checked_sub(1).and_then(|i| others.get(i)) {
        Some(above) => match others.get(to) {
            Some(below) => f32::midpoint(above.bottom(), below.top()),
            None => above.bottom(),
        },
        None => others.first()?.top(),
    };
    Some((to, line))
}

/// Form chrome of a stylekit besides its [`FieldWidget`]s.
pub trait FormKit: Sized {
    /// Heading of a form section with the agent `key`, e.g. from [`FormUi::section`].
    fn section(ui: &mut MineralUi<'_, Self>, key: StableId, title: &str) -> egui::Response;

    /// Line at height `y` across `span` where a dragged list item lands ([`ListItem::drag_handle`]).
    fn drop_indicator(ui: &mut MineralUi<'_, Self>, span: egui::Rangef, y: f32);

    /// Default gaps of the form containers ([`Row`](super::Row), [`Column`](super::Column),
    /// [`Table`](super::Table), [`LabelGrid`](super::LabelGrid)) and of a section body outside them.
    fn spacing(ui: &MineralUi<'_, Self>) -> FormSpacing;

    /// Field `label` drawn by a placement ([`LabelGrid`](super::LabelGrid), [`FormUi::labelled`]); default
    /// [`Self::text`] as [`TextRole::Label`], `*` appended when `required`.
    fn label(ui: &mut MineralUi<'_, Self>, label: &str, required: bool) -> egui::Response {
        if required {
            Self::text(ui, &format!("{label}*"), TextRole::Label)
        } else {
            Self::text(ui, label, TextRole::Label)
        }
    }

    /// Size of [`Self::label`] wrapped at `wrap_width` (infinite: one line).
    fn label_size(ui: &MineralUi<'_, Self>, label: &str, required: bool, wrap_width: f32) -> egui::Vec2 {
        if required {
            Self::text_size(ui, &format!("{label}*"), TextRole::Label, wrap_width)
        } else {
            Self::text_size(ui, label, TextRole::Label, wrap_width)
        }
    }

    /// Form-level `error` ([`FormUi::form_error`]); kits derive its salt from `form_salt`.
    fn form_error(ui: &mut MineralUi<'_, Self>, form_salt: &KeyedSalt, error: &str) -> egui::Response;

    /// `text` in the style of `role` ([`FormUi::text`], [`FormUi::labelled`], [`Table`](super::Table) headings);
    /// default egui labels, weak for [`TextRole::Note`], strong for [`TextRole::Heading`].
    fn text(ui: &mut MineralUi<'_, Self>, text: &str, role: TextRole) -> egui::Response {
        match role {
            TextRole::Note => ui.label(egui::RichText::new(text).weak()),
            TextRole::Heading => ui.label(egui::RichText::new(text).strong()),
            TextRole::Body | TextRole::Label => ui.label(text),
        }
    }

    /// Size of [`Self::text`] wrapped at `wrap_width` (infinite: one line), e.g. for a [`LabelGrid`](super::LabelGrid)
    /// column; default egui's body text.
    fn text_size(ui: &MineralUi<'_, Self>, text: &str, role: TextRole, wrap_width: f32) -> egui::Vec2 {
        let text = match role {
            TextRole::Heading => egui::RichText::new(text).strong(),
            _ => egui::RichText::new(text),
        };
        egui::WidgetText::from(text)
            .into_galley(ui, Some(egui::TextWrapMode::Wrap), wrap_width, egui::TextStyle::Body)
            .size()
    }
}

/// Gaps of a kit's form layout ([`FormKit::spacing`]); containers take them unless set on the container.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
#[must_use]
pub struct FormSpacing {
    /// Between children side by side: [`Row`](super::Row) children, [`Table`](super::Table) columns.
    pub gap: f32,
    /// Between rows: [`Column`](super::Column) children, [`Table`](super::Table) and
    /// [`LabelGrid`](super::LabelGrid) rows, a section body.
    pub row_gap: f32,
    /// Above a section heading in a [`LabelGrid`](super::LabelGrid).
    pub section_gap: f32,
    /// Under a section heading or a [`Table`](super::Table) heading row.
    pub heading_gap: f32,
    /// Between a label column and its controls.
    pub label_gap: f32,
    /// Least height of a field row: [`LabelGrid`](super::LabelGrid) rows beside the label column,
    /// [`Column`](super::Column) fields, [`Table`](super::Table) rows under the headings.
    pub min_row_height: f32,
}

impl FormSpacing {
    /// egui's item spacing: `gap` and `label_gap` horizontal, `row_gap` and `heading_gap` vertical, `section_gap`
    /// twice the vertical; no least row height.
    pub fn from_style(spacing: &egui::Spacing) -> Self {
        let (x, y) = (spacing.item_spacing.x, spacing.item_spacing.y);
        Self {
            gap: x,
            row_gap: y,
            section_gap: 2.0 * y,
            heading_gap: y,
            label_gap: x,
            min_row_height: 0.0,
        }
    }

    /// [`Self::gap`]; negative or non-finite values are 0.
    pub fn with_gap(mut self, gap: f32) -> Self {
        self.gap = crate::kit::sanitize::at_least(gap, 0.0.., "form spacing gap");
        self
    }

    /// [`Self::row_gap`]; negative or non-finite values are 0.
    pub fn with_row_gap(mut self, gap: f32) -> Self {
        self.row_gap = crate::kit::sanitize::at_least(gap, 0.0.., "form spacing row gap");
        self
    }

    /// [`Self::section_gap`]; negative or non-finite values are 0.
    pub fn with_section_gap(mut self, gap: f32) -> Self {
        self.section_gap = crate::kit::sanitize::at_least(gap, 0.0.., "form spacing section gap");
        self
    }

    /// [`Self::heading_gap`]; negative or non-finite values are 0.
    pub fn with_heading_gap(mut self, gap: f32) -> Self {
        self.heading_gap = crate::kit::sanitize::at_least(gap, 0.0.., "form spacing heading gap");
        self
    }

    /// [`Self::label_gap`]; negative or non-finite values are 0.
    pub fn with_label_gap(mut self, gap: f32) -> Self {
        self.label_gap = crate::kit::sanitize::at_least(gap, 0.0.., "form spacing label gap");
        self
    }

    /// [`Self::min_row_height`]; negative or non-finite values are 0.
    pub fn with_min_row_height(mut self, height: f32) -> Self {
        self.min_row_height = crate::kit::sanitize::at_least(height, 0.0.., "form spacing min row height");
        self
    }
}

/// Style of a line of form text ([`FormKit::text`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextRole {
    /// Running text.
    Body,
    /// Secondary text, e.g. a hint.
    Note,
    /// Name of a group of controls in a label column.
    Label,
    /// Heading of a [`Table`](super::Table) column.
    Heading,
}

/// What a layout fn returns into its caller's actions: `()` for none, `Vec<A>` for its own `A`s.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not forwarded as `{A}` actions",
    label = "returns actions this layout does not take",
    note = "declare the actions with `-> {A}` on the calling layout, or map them with `call(..) => map`"
)]
pub trait IntoActions<A> {
    /// Appends the actions to `out`.
    fn into_actions(self, out: &mut Vec<A>);
}

impl<A> IntoActions<A> for () {
    fn into_actions(self, _: &mut Vec<A>) {}
}

impl<T> IntoActions<T> for Vec<T> {
    fn into_actions(mut self, out: &mut Vec<T>) {
        out.append(&mut self);
    }
}

/// `add` on a [`FormUi`] over no value in `ui`, outside any form: rows, tables, text and widgets laid out as in a
/// form, e.g. a `view!` layout without `bind`. `id_salt` salts its children.
pub fn layout<K, R>(
    ui: &mut MineralUi<'_, K>,
    id_salt: impl Into<KeyedSalt>,
    add: impl FnOnce(&mut FormUi<'_, '_, K, ()>) -> R,
) -> R {
    let salt = id_salt.into();
    let (mut state, report, options) = (
        FormState::default(),
        Report::default(),
        SubmitOptions {
            submit: false,
            label: None,
        },
    );
    let mut pass = Pass::new(&salt, &mut state, &report, Mixed::Fields(&[]), &options);
    let mut unit = ();
    add(&mut FormUi {
        ui: ui.reborrow(),
        pass: &mut pass,
        value: &mut unit,
        context: &(),
        prefix: None,
        placed: Vec::new(),
        edits: &mut Edits::default(),
    })
}

/// [`FormUi::rest`] as a function item, e.g. `form.show_with(ui, form::rest)`: a method path keeps the lifetimes of
/// its impl and fails the closure bound.
pub fn rest<K, T: FormFields<K>>(f: &mut FormUi<'_, '_, K, T>) {
    f.rest();
}

/// Controls a [`FormKit`] draws for forms that submit or edit lists: [`FormUi::submit`], [`FormUi::footer`],
/// [`FormUi::divider`], [`FormUi::list_control`], [`FormUi::list_with`]. A kit for forms that apply each edit at
/// once can leave it out.
pub trait FormKitControls: FormKit {
    /// Submit control ([`FormUi::submit`]); a click submits.
    fn submit(ui: &mut MineralUi<'_, Self>, control: &SubmitControl<'_>) -> egui::Response;

    /// Line between list items or form parts ([`FormUi::divider`]).
    fn divider(ui: &mut MineralUi<'_, Self>) -> egui::Response;

    /// Glyph of a [`ListControl`], e.g. a font [`Icon`](crate::icon::Icon) or a painted one.
    type Glyph: Clone;

    /// Button of `control` keyed `salt` ([`FormUi::list_control`]); a click applies it.
    fn list_control(
        ui: &mut MineralUi<'_, Self>,
        salt: KeyedSalt,
        control: ListControl<'_, Self::Glyph>,
    ) -> egui::Response;
}

/// List change a list control applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ListAction {
    /// Appends an item.
    Add,
    /// Removes the item.
    Remove,
    /// Moves the item one up.
    MoveUp,
    /// Moves the item one down.
    MoveDown,
    /// Drag handle of the item ([`ListControls::drag`]); the core senses its drag.
    Drag,
}

impl ListAction {
    /// Default label, from the core catalog.
    pub fn label(self, i18n: &crate::i18n::I18n) -> String {
        use crate::i18n::msg;
        i18n.tr(match self {
            Self::Add => msg::LIST_ADD,
            Self::Remove => msg::LIST_REMOVE,
            Self::MoveUp => msg::LIST_MOVE_UP,
            Self::MoveDown => msg::LIST_MOVE_DOWN,
            Self::Drag => msg::LIST_DRAG,
        })
    }
}

/// Button of a [`ListAction`] for [`FormKitControls::list_control`]; `G` is the kit's
/// [`Glyph`](FormKitControls::Glyph).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[must_use]
pub struct ListControl<'a, G> {
    /// Change the button applies.
    pub action: ListAction,
    /// Accessible name; the text of a button that shows text.
    pub label: &'a str,
    /// Hover text; `None` leaves it to the kit, e.g. the label of an icon-only button.
    pub tooltip: Option<&'a str>,
    /// Glyph instead of the kit's.
    pub glyph: Option<G>,
    /// `false` greys the button out and keeps its place, e.g. moving the first item up.
    pub enabled: bool,
}

impl<'a, G> ListControl<'a, G> {
    /// Enabled, kit tooltip and glyph.
    pub const fn new(action: ListAction, label: &'a str) -> Self {
        Self {
            action,
            label,
            tooltip: None,
            glyph: None,
            enabled: true,
        }
    }

    /// See [`Self::tooltip`](field@Self::tooltip).
    pub const fn tooltip(mut self, tooltip: &'a str) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// See [`Self::glyph`](field@Self::glyph).
    pub fn glyph(mut self, glyph: impl Into<G>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// See [`Self::enabled`](field@Self::enabled).
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

// Overrides of one action's button.
struct Look<L, G> {
    label: Option<L>,
    tooltip: Option<L>,
    glyph: Option<G>,
}

impl<L, G> Default for Look<L, G> {
    fn default() -> Self {
        Self {
            label: None,
            tooltip: None,
            glyph: None,
        }
    }
}

// One `T` per list action.
#[derive(Default)]
struct PerAction<T> {
    add: T,
    remove: T,
    move_up: T,
    move_down: T,
    drag: T,
}

impl<T> PerAction<T> {
    fn get(&self, action: ListAction) -> &T {
        match action {
            ListAction::Add => &self.add,
            ListAction::Remove => &self.remove,
            ListAction::MoveUp => &self.move_up,
            ListAction::MoveDown => &self.move_down,
            ListAction::Drag => &self.drag,
        }
    }

    fn get_mut(&mut self, action: ListAction) -> &mut T {
        match action {
            ListAction::Add => &mut self.add,
            ListAction::Remove => &mut self.remove,
            ListAction::MoveUp => &mut self.move_up,
            ListAction::MoveDown => &mut self.move_down,
            ListAction::Drag => &mut self.drag,
        }
    }
}

impl<G: Clone> PerAction<Look<Label, G>> {
    // Label, tooltip and glyph per action; `add` labels the add button unless it has its own.
    fn resolve(&self, i18n: &crate::i18n::I18n, add: Option<&Label>) -> PerAction<(String, Option<String>, Option<G>)> {
        let one = |action: ListAction| {
            let look = self.get(action);
            let label = match (&look.label, add) {
                (Some(l), _) => l.text(i18n),
                (None, Some(l)) if action == ListAction::Add => l.text(i18n),
                _ => action.label(i18n),
            };
            (label, look.tooltip.as_ref().map(|t| t.text(i18n)), look.glyph.clone())
        };
        PerAction {
            add: one(ListAction::Add),
            remove: one(ListAction::Remove),
            move_up: one(ListAction::MoveUp),
            move_down: one(ListAction::MoveDown),
            drag: one(ListAction::Drag),
        }
    }
}

impl<G: Clone> PerAction<(String, Option<String>, Option<G>)> {
    fn control(&self, action: ListAction) -> ListControl<'_, G> {
        let (label, tooltip, glyph) = self.get(action);
        let mut control = ListControl::new(action, label);
        control.tooltip = tooltip.as_deref();
        control.glyph.clone_from(glyph);
        control
    }
}

/// Controls [`FormUi::list_with`] adds around list items; `G` is the kit's [`Glyph`](FormKitControls::Glyph).
#[must_use]
pub struct ListControls<'a, U, G> {
    divider: bool,
    remove: bool,
    reorder: bool,
    drag: bool,
    cells: bool,
    add: Option<(Label, Box<dyn FnMut() -> U + 'a>)>,
    looks: PerAction<Look<Label, G>>,
}

crate::kit::opaque_debug!(ListControls<'_, U, G>);

impl<U, G> Default for ListControls<'_, U, G> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, U, G> ListControls<'a, U, G> {
    /// No controls: items only.
    pub fn new() -> Self {
        Self {
            divider: false,
            remove: false,
            reorder: false,
            drag: false,
            cells: false,
            add: None,
            looks: PerAction::default(),
        }
    }

    /// Kit divider between items, spanning a [`Table`](super::Table) row.
    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }

    /// Remove button per item.
    pub fn remove(mut self, remove: bool) -> Self {
        self.remove = remove;
        self
    }

    /// Move up and down buttons per item.
    pub fn reorder(mut self, reorder: bool) -> Self {
        self.reorder = reorder;
        self
    }

    /// Drag handle per item ([`ListAction::Drag`]): drop the item between others to move it.
    pub fn drag(mut self, drag: bool) -> Self {
        self.drag = drag;
        self
    }

    /// Item children and controls as sibling children of the current placement, e.g. cells of a
    /// [`Table`](super::Table) row; default `false`, one [`Row`](super::Row) per item.
    pub fn cells(mut self, cells: bool) -> Self {
        self.cells = cells;
        self
    }

    /// Accessible name of `action`'s button, its text where it shows text; [`ListAction::Add`] defaults to the
    /// [`Self::append`] label, the others to [`ListAction::label`].
    pub fn label(mut self, action: ListAction, label: impl Into<Label>) -> Self {
        self.looks.get_mut(action).label = Some(label.into());
        self
    }

    /// Hover text of `action`'s button instead of the kit's.
    pub fn tooltip(mut self, action: ListAction, tooltip: impl Into<Label>) -> Self {
        self.looks.get_mut(action).tooltip = Some(tooltip.into());
        self
    }

    /// Glyph of `action`'s button instead of the kit's.
    pub fn glyph(mut self, action: ListAction, glyph: impl Into<G>) -> Self {
        self.looks.get_mut(action).glyph = Some(glyph.into());
        self
    }

    /// Add button after the items, labeled `label`, appending what `make` returns.
    pub fn append_with(mut self, label: impl Into<Label>, make: impl FnMut() -> U + 'a) -> Self {
        self.add = Some((label.into(), Box::new(make)));
        self
    }
}

impl<'a, U: Default + 'a, G> ListControls<'a, U, G> {
    /// Add button labeled `label` after the items, appending `U::default()`.
    pub fn append(self, label: impl Into<Label>) -> Self {
        self.append_with(label, U::default)
    }
}

/// Keys of the value `f` places, without naming its type (for generated layout code).
pub fn keys_of<K, T: FormKeys + FormModel>(_: &FormUi<'_, '_, K, T>) -> T::Keys {
    T::KEYS
}

/// Key a generated `set` writes through: [`FormUi::set`] for a field, [`FormUi::set_list`] for a list.
#[doc(hidden)]
pub trait SetKey<T: FormModel> {
    /// Value written.
    type Value;

    /// Writes `value` at this key of `f`'s value as a user edit.
    fn set_on<K>(self, f: &mut FormUi<'_, '_, K, T>, value: Self::Value);
}

impl<T: FormModel, V: FieldValue, Kd: FieldKind<V>> SetKey<T> for FieldKey<T, V, Kd> {
    type Value = V;

    fn set_on<K>(self, f: &mut FormUi<'_, '_, K, T>, value: V) {
        f.set(self, value);
    }
}

impl<T: FormModel, U: FormModel + Clone> SetKey<T> for ListKey<T, U> {
    type Value = Vec<U>;

    fn set_on<K>(self, f: &mut FormUi<'_, '_, K, T>, value: Vec<U>) {
        f.set_list(self, value);
    }
}

/// Submit control of a form for [`FormKitControls::submit`].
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

/// Declared fields of a form value, rendered in order by [`FormUi::rest`]: every [`VisitFields`] value whose fields
/// kit `K` renders (`#[derive(Form)]`, app derives, by hand), and [`DynForm`](super::DynForm). Indices are the
/// [`FieldKey`] indices, `0..field_count`.
pub trait FormFields<K>: FormModel {
    /// Number of declared fields.
    fn field_count(&self) -> usize;

    /// Shows the field declared at `index` through `f`.
    fn show_index(f: &mut FormUi<'_, '_, K, Self>, index: usize);
}

impl<K, T> FormFields<K> for T
where
    T: for<'f, 'a> VisitFields<FormUi<'f, 'a, K, T>>,
{
    fn field_count(&self) -> usize {
        <T as VisitFields<FormUi<'_, '_, K, T>>>::FIELD_COUNT
    }

    fn show_index(f: &mut FormUi<'_, '_, K, Self>, index: usize) {
        T::visit_index(f, index);
    }
}

impl<K: FieldWidget<Kd, V>, T: FormModel, V: FieldValue, Kd: FieldKind<V>> VisitField<T, V, Kd>
    for FormUi<'_, '_, K, T>
{
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>) {
        self.show(key);
    }
}

impl<K, T: FormModel, U: FormFields<K>> VisitNested<T, U> for FormUi<'_, '_, K, T> {
    fn visit_nested(&mut self, key: NestedKey<T, U>) {
        #[expect(
            clippy::redundant_closure_for_method_calls,
            reason = "the method path is not general over the `FormUi` lifetimes"
        )]
        self.nested(key, |f| f.rest());
    }
}

impl<K, T: FormModel, U: FormFields<K>> VisitOptional<T, U> for FormUi<'_, '_, K, T> {
    fn visit_optional(&mut self, key: OptionalKey<T, U>) {
        #[expect(
            clippy::redundant_closure_for_method_calls,
            reason = "the method path is not general over the `FormUi` lifetimes"
        )]
        self.optional(key, |f| f.rest());
    }
}

impl<K, E: FormModel, P: FormFields<K>> VisitVariant<E, P> for FormUi<'_, '_, K, E> {
    fn visit_variant(&mut self, key: VariantKey<E, P>) {
        #[expect(
            clippy::redundant_closure_for_method_calls,
            reason = "the method path is not general over the `FormUi` lifetimes"
        )]
        self.variant(key, |f| f.rest());
    }
}

// Keyed `<form salt>-<field path>-section`; waits for the first field of its section shown.
impl<K: FormKit, T: FormModel> VisitSection<T> for FormUi<'_, '_, K, T> {
    fn visit_section(&mut self, key: impl KeyName<Owner = T>, title: Label) {
        let path = self.path(key);
        let key = StableId::of(self.form_salt(), (path.salt().clone(), "section"));
        let title = title.text(self.ui.i18n());
        self.pass.wait(key, title);
    }
}

impl<K: FormKit, T: FormModel, U: FormFields<K>> VisitList<T, U> for FormUi<'_, '_, K, T> {
    fn visit_list(&mut self, key: ListKey<T, U>) {
        self.list(key, |f, _| f.rest());
    }
}

// What a reborrowed pass collected.
struct Collected<K> {
    fields: FormPass,
    widgets: Vec<(FieldId, egui::Id)>,
    edits: Vec<FormEdit>,
    gesture: EditGesture,
    submit: bool,
    control: Option<bool>,
    heading: Option<Heading<K>>,
    pending: Option<FieldPath>,
    placed_rect: Option<egui::Rect>,
}

// Section heading placed before the next field shown.
type Heading<K> = Box<dyn FnOnce(&mut MineralUi<'_, K>) -> egui::Response>;

// Form state of one pass, apart from the `Ui` the fields go in.
// Fields of a form standing for several differing values.
#[derive(Clone, Copy, Debug)]
pub(super) enum Mixed<'a> {
    Fields(&'a [FieldPath]),
    All,
}

impl Mixed<'_> {
    fn contains(self, path: &FieldPath) -> bool {
        match self {
            Self::Fields(fields) => fields.contains(path),
            Self::All => true,
        }
    }
}

pub(super) struct Pass<'a, K> {
    pub(super) salt: &'a KeyedSalt,
    pub(super) state: &'a mut FormState,
    pub(super) report: &'a Report,
    pub(super) fields: FormPass,
    // Response id of each field widget shown.
    pub(super) widgets: Vec<(FieldId, egui::Id)>,
    pub(super) edits: Vec<FormEdit>,
    pub(super) gesture: EditGesture,
    pub(super) mixed: Mixed<'a>,
    pub(super) filter: Option<&'a mut dyn FnMut(&str) -> bool>,
    // Enter in a field asked to submit.
    pub(super) submit: bool,
    // A submit control was placed, and whether it was clicked.
    pub(super) control: Option<bool>,
    pub(super) controls: &'a SubmitOptions,
    pub(super) placement: Option<&'a mut dyn Placement<K>>,
    // Cell of the next placed child.
    pub(super) cell: Cell,
    // Union of the children placed in this pass's container so far; `FormUi::list` reads it per item.
    placed_rect: Option<egui::Rect>,
    // Inside `FormUi::enabled(false, ..)`.
    pub(super) disabled: bool,
    pub(super) heading: Option<Heading<K>>,
    // Headings set so far; `FormUi::rest` drops one its own fields left waiting.
    pub(super) sections: usize,
    // Field holding typed text not yet written to the value.
    pub(super) pending: Option<FieldPath>,
    // Inside `FormUi::labelled`: fields hide their labels.
    pub(super) external: bool,
    // `FormUi::inline_label` for the next field.
    pub(super) inline_next: bool,
    // `FormUi::hidden_label` for the next field.
    pub(super) hidden_next: bool,
}

// Form options the submit control and error read.
pub(super) struct SubmitOptions {
    pub(super) submit: bool,
    pub(super) label: Option<String>,
}

impl<'a, K> Pass<'a, K> {
    pub(super) fn new(
        salt: &'a KeyedSalt,
        state: &'a mut FormState,
        report: &'a Report,
        mixed: Mixed<'a>,
        controls: &'a SubmitOptions,
    ) -> Self {
        Self {
            control: None,
            controls,
            salt,
            state,
            report,
            fields: FormPass::default(),
            widgets: Vec::new(),
            edits: Vec::new(),
            gesture: EditGesture::default(),
            mixed,
            filter: None,
            submit: false,
            placement: None,
            cell: Cell::new(),
            placed_rect: None,
            disabled: false,
            heading: None,
            sections: 0,
            pending: None,
            external: false,
            inline_next: false,
            hidden_next: false,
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
            fields: std::mem::take(&mut self.fields),
            widgets: std::mem::take(&mut self.widgets),
            edits: std::mem::take(&mut self.edits),
            gesture: EditGesture::default(),
            mixed: self.mixed,
            filter,
            submit: false,
            control: None,
            controls: self.controls,
            placement,
            cell: Cell::new(),
            placed_rect: None,
            disabled: self.disabled,
            heading: self.heading.take(),
            sections: self.sections,
            pending: self.pending.take(),
            external: self.external,
            inline_next: false,
            hidden_next: false,
        }
    }

    fn finish(self) -> Collected<K> {
        Collected {
            fields: self.fields,
            widgets: self.widgets,
            edits: self.edits,
            gesture: self.gesture,
            submit: self.submit,
            control: self.control,
            heading: self.heading,
            pending: self.pending,
            placed_rect: self.placed_rect,
        }
    }

    fn absorb(&mut self, c: Collected<K>) {
        self.fields = c.fields;
        self.widgets = c.widgets;
        self.edits = c.edits;
        self.gesture |= c.gesture;
        self.heading = c.heading;
        self.pending = c.pending;
        self.submit |= c.submit;
        if let Some(clicked) = c.control {
            self.control = Some(self.control.unwrap_or(false) | clicked);
        }
        if let Some(r) = c.placed_rect {
            self.placed_rect = Some(self.placed_rect.map_or(r, |p| p.union(r)));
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
        let disabled = self.disabled;
        let render = move |ui: &mut MineralUi<'_, K>, slot| guard(disabled, ui, |ui| render(ui, slot));
        let r = match self.placement.as_deref_mut() {
            Some(p) => p.place(ui, row, cell, Box::new(render)),
            None => render(ui, LabelSlot::Own),
        };
        self.note(&r);
        r
    }

    fn note(&mut self, r: &egui::Response) {
        self.placed_rect = Some(self.placed_rect.map_or(r.rect, |p| p.union(r.rect)));
    }

    fn wait(&mut self, key: StableId, title: String)
    where
        K: FormKit,
    {
        self.sections += 1;
        self.heading = Some(Box::new(move |ui| K::section(ui, key, &title)));
    }

    // Places a waiting heading, keeping the pending cell for the next child.
    fn flush(&mut self, ui: &mut MineralUi<'_, K>) {
        if let Some(heading) = self.heading.take() {
            let cell = std::mem::take(&mut self.cell);
            self.place(ui, FormRow::Section, |ui, _| heading(ui));
            self.cell = cell;
        }
    }

    fn list_edit(&mut self, list: &FieldPath, edit: FormEdit) {
        self.state.field_mut(list).edited();
        self.edits.push(edit);
    }

    // Response of a field not shown; drops the pending cell.
    fn hidden(&mut self, ui: &mut MineralUi<'_, K>, path: &FieldPath) -> egui::Response {
        self.cell = Cell::new();
        let id = super::field_id(&self.salt.join(path.salt()));
        ui.interact(egui::Rect::NOTHING, id, egui::Sense::hover())
    }

    pub(super) fn field<V: FieldValue, Kd: FieldKind<V>>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        path: &FieldPath,
        spec: &FieldSpec<V, Kd>,
        value: &mut V,
        inline: bool,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> FieldOutcome<V> {
        let inline = inline || std::mem::take(&mut self.inline_next);
        let hidden = std::mem::take(&mut self.hidden_next);
        let i18n = ui.i18n();
        let label = spec.label().text(i18n);
        if self.filter.as_mut().is_some_and(|keep| !keep(&label)) {
            self.fields.filter(path);
            return FieldOutcome {
                response: self.hidden(ui, path),
                edited: false,
                draft: None,
            };
        }
        self.fields.show(path);
        // A field placed again this pass gets its own widget salt; state and rules stay shared.
        let occurrence = self.widgets.iter().filter(|(f, _)| *f == path.id()).count();
        let salt = match occurrence {
            0 => self.salt.join(path.salt()),
            n => self.salt.join(path.salt()).child(n),
        };
        self.flush(ui);
        let supporting = spec.supporting_label().and_then(|l| l.optional(i18n));
        let required = self.report.is_required(path);
        let cell = std::mem::take(&mut self.cell);
        let state = self.state.field_mut(path);
        let mut ctx = FieldCtx {
            salt,
            spec,
            label: &label,
            supporting: supporting.as_deref(),
            value,
            state,
            required,
            mixed: self.mixed.contains(path),
            refresh: false,
            changed: false,
            ended: false,
            activated: false,
            submit: false,
            pending: false,
            draft: None,
            slot: slot_of(self.external || hidden, inline && !hidden, LabelSlot::Own),
            group_disabled: self.disabled,
        };
        // A hidden label takes no label column or table heading, as an inline one.
        let row = FormRow::Field {
            label: &label,
            required,
            inline: inline || hidden,
            disabled: self.disabled || spec.is_disabled(),
        };
        let (disabled, external) = (self.disabled, self.external || hidden);
        let inline = inline && !hidden;
        let response = match self.placement.as_deref_mut() {
            Some(p) => p.place(
                ui,
                row,
                cell,
                Box::new(|ui, slot| {
                    ctx.slot = slot_of(external, inline, slot);
                    guard(disabled, ui, |ui| render(ui, &mut ctx))
                }),
            ),
            None => guard(disabled, ui, |ui| render(ui, &mut ctx)),
        };
        if ctx.refresh {
            self.fields.refresh(path);
        }
        self.widgets.push((path.id(), response.id));
        let FieldCtx {
            changed,
            ended,
            activated,
            submit,
            pending,
            draft,
            ..
        } = ctx;
        if changed {
            self.edits.push(FormEdit::Field(path.clone()));
        }
        if activated {
            self.edits.push(FormEdit::Activated(path.clone()));
        }
        self.gesture |= self
            .state
            .track_gesture(path.id(), changed || activated, ended || activated);
        self.submit |= submit;
        if pending {
            self.pending = Some(path.clone());
        }
        self.note(&response);
        FieldOutcome {
            response,
            edited: changed || activated,
            draft: draft.filter(|_| pending),
        }
    }
}

pub(super) struct FieldOutcome<V> {
    pub(super) response: egui::Response,
    pub(super) edited: bool,
    pub(super) draft: Option<V>,
}

// Typed edits of one `FormUi` level this pass, and the typed draft of its pending field.
pub(super) struct Edits<E> {
    pub(super) done: Vec<E>,
    pub(super) pending: Option<E>,
}

impl<E> Default for Edits<E> {
    fn default() -> Self {
        Self {
            done: Vec::new(),
            pending: None,
        }
    }
}

impl<E> Extend<E> for Edits<E> {
    fn extend<I: IntoIterator<Item = E>>(&mut self, iter: I) {
        self.done.extend(iter);
    }
}

impl<E> Edits<E> {
    // A child level's edits as this level's.
    fn absorb<C>(&mut self, child: Edits<C>, wrap: impl Fn(C) -> Option<E>) {
        self.done.extend(child.done.into_iter().filter_map(&wrap));
        if let Some(p) = child.pending.and_then(&wrap) {
            self.pending = Some(p);
        }
    }
}

/// Places the fields of a form value `T` (the whole form, or a nested value or list item of it) and the content
/// between them, in the current [`Container`].
pub struct FormUi<'f, 'a, K, T: FormModel> {
    pub(super) ui: MineralUi<'f, K>,
    pub(super) pass: &'f mut Pass<'a, K>,
    pub(super) value: &'f mut T,
    pub(super) context: &'f T::Context,
    pub(super) prefix: Option<FieldPath>,
    pub(super) placed: Vec<usize>,
    // Typed edits of this value this pass; `nested`, `variant` and `list` wrap their children's.
    pub(super) edits: &'f mut Edits<T::Edit>,
}

impl<K, T: FormModel> fmt::Debug for FormUi<'_, '_, K, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormUi").finish_non_exhaustive()
    }
}

impl<'f, 'a, K, T: FormModel> FormUi<'f, 'a, K, T> {
    /// Ui the fields are placed in, for content outside the container's placement.
    pub fn ui(&mut self) -> &mut MineralUi<'f, K> {
        &mut self.ui
    }

    /// Form salt; field widgets derive their salts from it.
    pub fn form_salt(&self) -> &KeyedSalt {
        self.pass.salt
    }

    /// Response id of the first widget of field `key` (focus, scroll to it); `None` until it is shown this pass.
    pub fn field_id(&self, key: impl KeyName<Owner = T>) -> Option<egui::Id> {
        widget_of(&self.pass.widgets, self.path(key).id())
    }

    /// Rule results of the value at the start of this pass.
    pub fn report(&self) -> &Report {
        self.pass.report
    }

    /// Value these fields edit.
    pub fn value(&self) -> &T {
        self.value
    }

    /// Context of the value these fields edit, as its parent provides it ([`FormModel::Context`]).
    pub fn context(&self) -> &'f T::Context {
        self.context
    }

    /// Value these fields edit; edits through it are code edits, not user edits.
    pub fn value_mut(&mut self) -> &mut T {
        self.value
    }

    /// [`Self::ui`] and [`Self::value_mut`] at once, e.g. for app content that reads the value.
    pub fn split(&mut self) -> (&mut MineralUi<'f, K>, &mut T) {
        (&mut self.ui, self.value)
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
        self.prefix
            .as_ref()
            .map_or_else(|| FieldPath::named(key.name()), |p| p.then(key))
    }

    pub(super) fn mark(&mut self, key: impl KeyName) {
        self.mark_index(key.index());
    }

    pub(super) fn mark_index(&mut self, index: usize) {
        if !self.placed.contains(&index) {
            self.placed.push(index);
        }
    }

    /// Ends the container's row in progress, e.g. of a [`Table`](super::Table); a no-op in containers without
    /// rows.
    pub fn end_row(&mut self) {
        if let Some(p) = self.pass.placement.as_deref_mut() {
            p.end_row(&mut self.ui);
        }
    }

    /// Sizes the next child this places (field, content or container) in its container.
    pub fn cell(&mut self, cell: Cell) -> &mut Self {
        self.pass.cell = cell;
        self
    }

    /// Field `key` in the kit widget of its kind.
    pub fn show<V: FieldValue, Kd: FieldKind<V>>(&mut self, key: FieldKey<T, V, Kd>) -> egui::Response
    where
        K: FieldWidget<Kd, V>,
    {
        self.field_of(key, K::inline_label, show_field)
    }

    /// Field `key` in the kit widget of its kind, dressed by the props `props` sets, e.g. `|p| p.icon(..)`.
    pub fn show_with<V: FieldValue, Kd: FieldKind<V>>(
        &mut self,
        key: FieldKey<T, V, Kd>,
        props: impl FnOnce(<K as FieldWidget<Kd, V>>::Props) -> <K as FieldWidget<Kd, V>>::Props,
    ) -> egui::Response
    where
        K: FieldWidget<Kd, V>,
    {
        let props = props(Default::default());
        self.field_of(key, K::inline_label, |ui, f| K::show(ui, f, &props))
    }

    /// Writes `value` to field `key` as a user edit, e.g. from a button: marks it dirty, updates its shown error as
    /// an edit does and reports it in [`FormResponse::edits`](super::FormResponse::edits).
    pub fn set<V: FieldValue, Kd: FieldKind<V>>(&mut self, key: FieldKey<T, V, Kd>, value: V) {
        let path = self.path(key);
        let on_change = key.spec(self.value, self.context).validates_on() == ValidateOn::Change;
        self.edits.extend(key.edit(value.clone()));
        *key.get_mut(self.value) = value;
        self.pass.state.field_mut(&path).edited();
        if on_change {
            self.pass.fields.refresh(&path);
        }
        self.pass.edits.push(FormEdit::Field(path));
    }

    /// `add` on a [`FormUi`] over no value, in the same pass and container, e.g. a layout of buttons and text that
    /// binds no field.
    pub fn unbound<R>(&mut self, add: impl FnOnce(&mut FormUi<'_, '_, K, ()>) -> R) -> R {
        let (mut unit, mut edits) = ((), Edits::default());
        let mut f = FormUi {
            ui: self.ui.reborrow(),
            pass: &mut *self.pass,
            value: &mut unit,
            context: &(),
            prefix: None,
            placed: Vec::new(),
            edits: &mut edits,
        };
        add(&mut f)
    }

    /// Field `key` in a widget `render` draws, e.g. a kit widget variant or an app control.
    pub fn custom<V: FieldValue, Kd: FieldKind<V>>(
        &mut self,
        key: FieldKey<T, V, Kd>,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        self.field_of(key, |_| false, render)
    }

    fn field_of<V: FieldValue, Kd: FieldKind<V>>(
        &mut self,
        key: FieldKey<T, V, Kd>,
        inline: impl FnOnce(&FieldSpec<V, Kd>) -> bool,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        self.mark(key);
        let path = self.path(key);
        if !key.is_visible(self.value, self.context) {
            return self.pass.hidden(&mut self.ui, &path);
        }
        let spec = key.spec(self.value, self.context);
        let inline = inline(&spec);
        let value = key.get_mut(self.value);
        let out = self.pass.field(&mut self.ui, &path, &spec, value, inline, render);
        if out.edited {
            self.edits.extend(key.edit(value.clone()));
        }
        if let Some(draft) = out.draft {
            self.edits.pending = key.edit(draft);
        }
        out.response
    }

    /// Field at the absolute `path` bound to `value` outside the declared fields, e.g. an enum variant's data or app
    /// state (build it from [`Self::prefix`] inside [`Self::nested`] and [`Self::list`]); the rules see it only when
    /// they check the same path.
    pub fn bind<V: FieldValue, Kd: FieldKind<V>>(
        &mut self,
        path: impl Into<FieldPath>,
        spec: &FieldSpec<V, Kd>,
        value: &mut V,
        render: impl FnOnce(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response,
    ) -> egui::Response {
        self.pass
            .field(&mut self.ui, &path.into(), spec, value, false, render)
            .response
    }

    /// Fields of the nested value of `key`; `None` while hidden ([`NestedKey::show_if`]).
    pub fn nested<U: FormModel, R>(
        &mut self,
        key: NestedKey<T, U>,
        add: impl FnOnce(&mut FormUi<'_, 'a, K, U>) -> R,
    ) -> Option<R> {
        self.mark(key);
        if !key.is_visible(self.value, self.context) {
            return None;
        }
        let prefix = Some(self.path(key));
        let mut edits = Edits::default();
        let r = add(&mut FormUi {
            ui: self.ui.reborrow(),
            pass: &mut *self.pass,
            context: key.context(self.context),
            value: key.get_mut(self.value),
            prefix,
            placed: Vec::new(),
            edits: &mut edits,
        });
        self.edits.absorb(edits, |e| key.edit(e));
        Some(r)
    }

    /// Fields of the optional nested value of `key`; `None` while it is `None` or hidden ([`OptionalKey::show_if`]).
    /// Edits inside it report as [`OptionEdit::Inner`].
    pub fn optional<U: FormModel, R>(
        &mut self,
        key: OptionalKey<T, U>,
        add: impl FnOnce(&mut FormUi<'_, 'a, K, U>) -> R,
    ) -> Option<R> {
        self.mark(key);
        if !key.is_visible(self.value, self.context) {
            return None;
        }
        let prefix = Some(self.path(key));
        let context = key.context(self.context);
        let value = key.get_mut(self.value).as_mut()?;
        let mut edits = Edits::default();
        let r = add(&mut FormUi {
            ui: self.ui.reborrow(),
            pass: &mut *self.pass,
            context,
            value,
            prefix,
            placed: Vec::new(),
            edits: &mut edits,
        });
        self.edits.absorb(edits, |e| key.edit(OptionEdit::Inner(e)));
        Some(r)
    }

    /// Writes `value` (`None` clears) to `key` as one user edit, e.g. from a toggle: marks it dirty and reports
    /// [`OptionEdit::Set`] and [`FormEdit::Replaced`].
    pub fn set_optional<U: FormModel + Clone>(&mut self, key: OptionalKey<T, U>, value: Option<U>) {
        let path = self.path(key);
        self.edits.extend(key.edit(OptionEdit::Set(value.clone())));
        *key.get_mut(self.value) = value;
        self.pass.list_edit(&path, FormEdit::Replaced(path.clone()));
    }

    /// Fields of the value of variant `key` of this enum value; `None` while another variant is active or it is
    /// hidden ([`VariantKey::show_if`]).
    pub fn variant<P: FormModel, R>(
        &mut self,
        key: VariantKey<T, P>,
        add: impl FnOnce(&mut FormUi<'_, 'a, K, P>) -> R,
    ) -> Option<R> {
        self.mark(key);
        if !key.is_visible(self.value, self.context) {
            return None;
        }
        let prefix = Some(self.path(key));
        let context = key.context(self.context);
        let value = key.get_mut(self.value)?;
        let mut edits = Edits::default();
        let r = add(&mut FormUi {
            ui: self.ui.reborrow(),
            pass: &mut *self.pass,
            context,
            value,
            prefix,
            placed: Vec::new(),
            edits: &mut edits,
        });
        self.edits.absorb(edits, |e| key.edit(e));
        Some(r)
    }

    /// Fields of each item of list `key`; `item` removes or moves it after the loop, reported as
    /// [`FormEdit`]s. None while hidden ([`ListKey::show_if`]). Returns the rect each item's children cover, in item
    /// order before the moves ([`egui::Rect::NOTHING`] for an item that placed nothing), e.g. for drag targets.
    /// Items of a keyed list (`#[form(list, key = ..)]`, [`ListKey::keyed`]) keep their state, focus and drafts
    /// when the app re-sorts them, e.g. on every edit.
    /// Each item ends the container's row ([`Self::end_row`]): one [`Table`](super::Table) row per item.
    pub fn list<U: FormModel>(
        &mut self,
        key: ListKey<T, U>,
        mut add: impl FnMut(&mut FormUi<'_, 'a, K, U>, &mut ListItem),
    ) -> Vec<egui::Rect>
    where
        K: FormKit,
    {
        self.mark(key);
        if !key.is_visible(self.value, self.context) {
            return Vec::new();
        }
        let path = self.path(key);
        let context = key.context(self.context);
        let items = key.get_mut(self.value);
        let len = items.len();
        let mut ops = Vec::new();
        let mut drag = None;
        let mut rows = vec![egui::Rect::NOTHING; len];
        for index in key.display_order(items) {
            let Some(value) = items.get_mut(index) else {
                continue;
            };
            let prefix = Some(key.item_under(&path, index, value));
            let mut item = ListItem {
                index,
                len,
                sorted: key.is_sorted(),
                op: None,
                dragging: false,
                dropped: false,
            };
            let outer = self.pass.placed_rect.take();
            let mut edits = Edits::default();
            add(
                &mut FormUi {
                    ui: self.ui.reborrow(),
                    pass: &mut *self.pass,
                    value,
                    context,
                    prefix,
                    placed: Vec::new(),
                    edits: &mut edits,
                },
                &mut item,
            );
            self.edits
                .absorb(edits, |edit| key.edit(ListEdit::Item { index, edit }));
            if let Some(p) = self.pass.placement.as_deref_mut() {
                p.end_row(&mut self.ui);
            }
            let row = self.pass.placed_rect.take();
            if let (Some(slot), Some(r)) = (rows.get_mut(index), row) {
                *slot = r;
            }
            self.pass.placed_rect = match (outer, row) {
                (Some(o), Some(r)) => Some(o.union(r)),
                (o, r) => o.or(r),
            };
            ops.extend(item.op.map(|op| (index, op)));
            if item.dragging || item.dropped {
                drag = Some((index, item.dropped));
            }
        }
        if let Some((from, dropped)) = drag {
            let pointer = self.ui.ctx().input(|i| i.pointer.latest_pos());
            if let Some((to, line)) = pointer.and_then(|p| drop_target(&rows, from, p.y)) {
                let span = rows.iter().fold(egui::Rect::NOTHING, |a, r| a.union(*r)).x_range();
                K::drop_indicator(&mut self.ui, span, line);
                if dropped && to != from {
                    ops.retain(|(i, _)| *i != from);
                    ops.push((from, ListOp::Move(to)));
                    ops.sort_by_key(|(i, _)| *i);
                }
            }
        }
        // Later items first, so earlier indices stay valid; a sorted list collects them in display order.
        ops.sort_by_key(|(i, _)| *i);
        for (index, op) in ops.into_iter().rev() {
            let edit = match op {
                ListOp::Remove if index < items.len() => {
                    items.remove(index);
                    (
                        FormEdit::Removed {
                            list: path.clone(),
                            index,
                        },
                        ListEdit::Removed { index },
                    )
                }
                ListOp::Move(to) if index < items.len() && to < items.len() && to != index => {
                    let moved = items.remove(index);
                    items.insert(to, moved);
                    (
                        FormEdit::Moved {
                            list: path.clone(),
                            from: index,
                            to,
                        },
                        ListEdit::Moved { from: index, to },
                    )
                }
                _ => continue,
            };
            let (edit, typed) = edit;
            self.pass.list_edit(&path, edit);
            self.edits.extend(key.edit(typed));
        }
        rows
    }

    /// [`Self::list`] with the kit's `controls` ([`FormKitControls::list_control`], [`FormKitControls::divider`]): item
    /// controls follow the item's content in a [`Row`](super::Row), or as sibling children with
    /// [`ListControls::cells`]; the add button, keyed `<list>-add`, follows the items. Returns [`Self::list`]'s row
    /// rects.
    pub fn list_with<U: FormModel + Clone>(
        &mut self,
        key: ListKey<T, U>,
        controls: ListControls<'_, U, K::Glyph>,
        mut add: impl FnMut(&mut FormUi<'_, '_, K, U>, &mut ListItem),
    ) -> Vec<egui::Rect>
    where
        K: FormKitControls,
    {
        let mut controls = controls;
        let append = controls.add.take();
        let (divider, cells) = (controls.divider, controls.cells);
        let bare = !controls.remove && !controls.reorder && !controls.drag;
        let rows = self.list(key, |f, item| {
            if divider && item.index() > 0 {
                f.cell(Cell::new().span(usize::MAX));
                f.divider();
            }
            if cells {
                add(f, item);
                item.controls(f, &controls);
                return;
            }
            if bare {
                add(f, item);
                return;
            }
            let row = f.salt("item").id_salt();
            f.within(Row::new(row), |f| {
                f.cell(Cell::new().stretch(1.0));
                f.within(Column::new(), |f| add(f, item));
                item.controls(f, &controls);
            });
        });
        if let Some((label, mut make)) = append {
            let looks = controls.looks.resolve(self.ui.i18n(), Some(&label));
            let part = format!("{}-add", key.name());
            if self.list_control(part, looks.control(ListAction::Add)).clicked() {
                self.insert(key, usize::MAX, make());
            }
        }
        rows
    }

    /// Kit add button for list `key` anywhere in the form, keyed `<list>-add`, labeled `label`: a click appends
    /// what `make` returns ([`FormEdit::Inserted`]).
    pub fn list_add<U: FormModel + Clone>(
        &mut self,
        key: ListKey<T, U>,
        label: impl Into<Label>,
        make: impl FnOnce() -> U,
    ) -> egui::Response
    where
        K: FormKitControls,
    {
        let label = label.into().text(self.ui.i18n());
        let part = format!("{}-add", key.name());
        let r = self.list_control(part, ListControl::new(ListAction::Add, &label));
        if r.clicked() {
            self.insert(key, usize::MAX, make());
        }
        r
    }

    /// Replaces list `key` with `items` as one user edit ([`FormEdit::Replaced`]), e.g. a sort or a paste.
    pub fn set_list<U: FormModel + Clone>(&mut self, key: ListKey<T, U>, items: Vec<U>) {
        let path = self.path(key);
        self.edits.extend(key.edit(ListEdit::Replaced(items.clone())));
        *key.get_mut(self.value) = items;
        self.pass.list_edit(&path, FormEdit::Replaced(path.clone()));
    }

    /// Inserts `item` at `index` (clamped to the length) of list `key`, as a user edit
    /// ([`FormEdit::Inserted`]), e.g. from an add button.
    pub fn insert<U: FormModel + Clone>(&mut self, key: ListKey<T, U>, index: usize, item: U) {
        let path = self.path(key);
        let items = key.get_mut(self.value);
        let index = index.min(items.len());
        self.edits.extend(key.edit(ListEdit::Inserted {
            index,
            item: item.clone(),
        }));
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
        let sections = self.pass.sections;
        for i in 0..self.value.field_count() {
            if !self.placed.contains(&i) {
                T::show_index(self, i);
            }
        }
        if self.pass.sections != sections {
            self.pass.heading = None;
        }
    }

    /// Places `container` as one child and the children `add` places inside it, e.g. a [`Row`](super::Row) or a kit form
    /// grid; fields keep their state. A waiting [`Self::section`] heading goes before the container, inside
    /// [`Self::filtered`] before the first field shown in it.
    pub fn within(
        &mut self,
        container: impl Container<K>,
        add: impl FnOnce(&mut FormUi<'_, '_, K, T>),
    ) -> egui::Response {
        if self.pass.filter.is_none() {
            self.pass.flush(&mut self.ui);
        }
        self.place(FormRow::Full, |f, _| {
            let FormUi {
                ui,
                pass,
                value,
                context,
                prefix,
                placed,
                edits,
            } = f;
            container.contain(ui, |ui, placement| {
                let mut inner = pass.reborrow(None, Some(placement));
                let mut f = FormUi {
                    ui: ui.reborrow(),
                    pass: &mut inner,
                    value: &mut **value,
                    context: *context,
                    prefix: prefix.clone(),
                    placed: std::mem::take(&mut *placed),
                    edits: &mut **edits,
                };
                add(&mut f);
                *placed = f.placed;
                let collected = inner.finish();
                pass.absorb(collected);
            })
        })
    }

    /// Shows only the fields whose label in the active locale `keep` accepts, e.g. a settings search, replacing an
    /// outer filter; hidden fields keep their state and rules. A [`Self::section`] heading waits for the first
    /// field shown after it.
    pub fn filtered<R>(
        &mut self,
        keep: &mut dyn FnMut(&str) -> bool,
        add: impl FnOnce(&mut FormUi<'_, '_, K, T>) -> R,
    ) -> R {
        let mut inner = self.pass.reborrow(Some(keep), None);
        let mut f = FormUi {
            ui: self.ui.reborrow(),
            pass: &mut inner,
            value: &mut *self.value,
            context: self.context,
            prefix: self.prefix.clone(),
            placed: std::mem::take(&mut self.placed),
            edits: &mut *self.edits,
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
        K: FormKitControls,
    {
        if !self.pass.controls.submit {
            return None;
        }
        let control = SubmitControl {
            form_salt: self.pass.salt,
            label: self.pass.controls.label.as_deref(),
            enabled: !self.pass.state.submitting(),
        };
        let r = self.pass.place(&mut self.ui, FormRow::Full, |ui, _| {
            <K as FormKitControls>::submit(ui, &control)
        });
        self.pass.control = Some(self.pass.control.unwrap_or(false) | r.clicked());
        Some(r)
    }

    /// Form-level error ([`FormState::form_error`]) in the kit's style; `None` without one.
    pub fn form_error(&mut self) -> Option<egui::Response>
    where
        K: FormKit,
    {
        let error = self.pass.state.form_error()?.message(self.ui.i18n());
        let salt = self.pass.salt;
        Some(
            self.pass
                .place(&mut self.ui, FormRow::Full, |ui, _| K::form_error(ui, salt, &error)),
        )
    }

    /// Kit's divider ([`FormKitControls::divider`]).
    pub fn divider(&mut self) -> egui::Response
    where
        K: FormKitControls,
    {
        self.pass.place(&mut self.ui, FormRow::Full, |ui, _| K::divider(ui))
    }

    /// Kit's button of `control` keyed [`Self::salt`]`(part)`; the caller applies it on a click, e.g. through
    /// [`ListItem::remove`] or [`Self::insert`].
    pub fn list_control(
        &mut self,
        part: impl KeySalt + egui::AsIdSalt,
        control: ListControl<'_, K::Glyph>,
    ) -> egui::Response
    where
        K: FormKitControls,
    {
        let salt = self.salt(part);
        self.pass
            .place(&mut self.ui, FormRow::Full, |ui, _| K::list_control(ui, salt, control))
    }

    /// [`Self::form_error`] then [`Self::submit`], as a kit's `show` ends a form.
    pub fn footer(&mut self)
    where
        K: FormKitControls,
    {
        self.form_error();
        self.submit();
    }

    /// Heading of the fields that follow, keyed `<form salt>-<salt>`, under a nested value `<form salt>-<path>-<salt>`.
    /// Inside [`Self::filtered`] it waits for the first field shown after it and returns `None`.
    pub fn section(&mut self, salt: impl KeySalt, title: impl Into<Label>) -> Option<egui::Response>
    where
        K: FormKit,
    {
        let key = match &self.prefix {
            Some(p) => StableId::of(&self.pass.salt.join(p.salt()), salt),
            None => StableId::of(self.form_salt(), salt),
        };
        let title = title.into().text(self.ui.i18n());
        if self.pass.filter.is_some() {
            self.pass.wait(key, title);
            return None;
        }
        self.pass.heading = None;
        Some(
            self.pass
                .place(&mut self.ui, FormRow::Section, |ui, _| K::section(ui, key, &title)),
        )
    }

    /// [`Self::section`] heading over the children `add` places; inside [`Self::filtered`] it shows only with a
    /// field shown in it.
    pub fn section_with<R>(
        &mut self,
        salt: impl KeySalt,
        title: impl Into<Label>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> R
    where
        K: FormKit,
    {
        let shown = self.section(salt, title).is_some();
        let sections = self.pass.sections;
        // Outside a container the body takes the kit's row gap.
        let outer = self.pass.placement.is_none().then(|| {
            let gap = K::spacing(&self.ui).row_gap;
            std::mem::replace(&mut self.ui.spacing_mut().item_spacing.y, gap)
        });
        let r = add(self);
        if let Some(gap) = outer {
            self.ui.spacing_mut().item_spacing.y = gap;
        }
        if !shown && self.pass.sections == sections {
            self.pass.heading = None;
        }
        r
    }

    /// `text` in the kit's `role` style spanning the container.
    pub fn text(&mut self, text: impl Into<Label>, role: TextRole) -> egui::Response
    where
        K: FormKit,
    {
        let text = text.into().text(self.ui.i18n());
        self.pass
            .place(&mut self.ui, FormRow::Full, |ui, _| K::text(ui, &text, role))
    }

    /// Places what `add` places as one child named `label`: in the container's label column (a
    /// [`LabelGrid`](super::LabelGrid)) or above it. Fields inside hide their visible labels and keep them as
    /// their accessible names, unless their label is [inline](Self::inline_label).
    pub fn labelled(&mut self, label: impl Into<Label>, add: impl FnOnce(&mut FormUi<'_, '_, K, T>)) -> egui::Response
    where
        K: FormKit,
    {
        if self.pass.filter.is_none() {
            self.pass.flush(&mut self.ui);
        }
        let text = label.into().text(self.ui.i18n());
        let row = FormRow::Field {
            label: &text,
            required: false,
            inline: false,
            disabled: self.pass.disabled,
        };
        self.place(row, |f, slot| {
            let dir = f.ui.i18n().direction();
            let outer = std::mem::replace(&mut f.pass.external, true);
            let r = f.child(egui::UiBuilder::new().layout(dir.column()), |f| {
                if slot == LabelSlot::Own {
                    K::label(&mut f.ui, &text, false);
                }
                add(f);
            });
            f.pass.external = outer;
            r.response
        })
    }

    /// Treats the next field as one with an inline label ([`FieldWidget::inline_label`]): no [`Table`](super::Table)
    /// heading, the control column of a [`LabelGrid`](super::LabelGrid), its label shown under
    /// [`Self::labelled`].
    pub fn inline_label(&mut self) -> &mut Self {
        self.pass.inline_next = true;
        self
    }

    /// Draws no label for the next field and keeps it as the field's accessible name, e.g. for a search box, a
    /// unit after a number or a field under a heading that names it: no label column or
    /// [`Table`](super::Table) heading, [`LabelSlot::External`] for the widget.
    pub fn hidden_label(&mut self) -> &mut Self {
        self.pass.hidden_next = true;
        self
    }

    // `add` in a child `Ui` of this one, same pass.
    fn child<R>(
        &mut self,
        builder: egui::UiBuilder,
        add: impl FnOnce(&mut FormUi<'_, '_, K, T>) -> R,
    ) -> egui::InnerResponse<R> {
        let FormUi {
            ui,
            pass,
            value,
            context,
            prefix,
            placed,
            edits,
        } = self;
        ui.scope_builder(builder, |ui| {
            let mut f = FormUi {
                ui: ui.reborrow(),
                pass: &mut **pass,
                value: &mut **value,
                context: *context,
                prefix: prefix.clone(),
                placed: std::mem::take(&mut *placed),
                edits: &mut **edits,
            };
            let r = add(&mut f);
            *placed = f.placed;
            r
        })
    }

    /// Greys out what `add` places while `enabled` is `false`: fields report [`FieldCtx::disabled`], other
    /// content gets a disabled `Ui`. Rules still run.
    pub fn enabled<R>(&mut self, enabled: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.pass.disabled;
        self.pass.disabled |= !enabled;
        let r = add(self);
        self.pass.disabled = outer;
        r
    }

    /// Empty child taking the width left in a [`Row`](super::Row), or what a pending [`Self::cell`] sets.
    pub fn spacer(&mut self) -> egui::Response {
        if self.pass.cell == Cell::new() {
            self.pass.cell = Cell::new().stretch(1.0);
        }
        self.content(|ui, _| ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover()))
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
        add: impl FnOnce(&mut FormUi<'_, '_, K, T>, LabelSlot) -> egui::Response,
    ) -> egui::Response {
        let cell = std::mem::take(&mut self.pass.cell);
        let placement = self.pass.placement.take();
        let disabled = self.pass.disabled;
        let FormUi {
            ui,
            pass,
            value,
            context,
            prefix,
            placed,
            edits,
        } = self;
        // Content of the child is not laid out by the outer placement.
        let render = |ui: &mut MineralUi<'_, K>, slot| {
            guard(disabled, ui, |ui| {
                let mut f = FormUi {
                    ui: ui.reborrow(),
                    pass: &mut **pass,
                    value: &mut **value,
                    context: *context,
                    prefix: prefix.clone(),
                    placed: std::mem::take(&mut *placed),
                    edits: &mut **edits,
                };
                let r = add(&mut f, slot);
                *placed = f.placed;
                r
            })
        };
        let r = match placement {
            Some(placement) => {
                let r = placement.place(ui, row, cell, Box::new(render));
                self.pass.placement = Some(placement);
                r
            }
            None => render(ui, LabelSlot::Own),
        };
        self.pass.note(&r);
        r
    }
}

// Slot a field gets: hidden under a `FormUi::labelled` label unless its label is inline.
fn slot_of(external: bool, inline: bool, slot: LabelSlot) -> LabelSlot {
    if external && !inline { LabelSlot::External } else { slot }
}

pub(super) fn widget_of(widgets: &[(FieldId, egui::Id)], field: FieldId) -> Option<egui::Id> {
    widgets.iter().find(|(f, _)| *f == field).map(|(_, id)| *id)
}

// `add` on a disabled child `Ui` while `disabled`.
fn guard<K, R>(disabled: bool, ui: &mut MineralUi<'_, K>, add: impl FnOnce(&mut MineralUi<'_, K>) -> R) -> R {
    if disabled {
        ui.scope_builder(egui::UiBuilder::new().disabled(), add).inner
    } else {
        add(ui)
    }
}
