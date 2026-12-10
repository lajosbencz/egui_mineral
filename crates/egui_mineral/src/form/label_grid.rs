use egui::{Align, Id, Rangef, Rect, Response, Sense, UiBuilder, pos2, vec2};

use super::{Cell, Container, FormKit, FormRow, LabelSlot, PlaceRender, Placement};
use crate::i18n::DirectionExt as _;
use crate::layout::{FormRows, LabelWidth, StackBelow};
use crate::widget::{AsResponse, MineralUi};

/// Two-column form [`Container`] for any [`FormKit`]: labels ([`FormKit::label`]) in a column as wide as the
/// widest label, controls beside them; below [`Self::stack_below`] labels stack above their controls. Fields hide
/// their own label ([`LabelSlot::External`]) and are named by the column's label; widgets with an
/// [inline label](super::FieldWidget::inline_label) take the control column. A child with a
/// [`Cell::span`] above 1 spans both columns from the row's start edge and shows its own label, e.g. a full-width
/// check box; a [`Cell::min_height`] replaces [`Self::min_row_height`] for its row. Gaps default to
/// [`FormKit::spacing`].
#[derive(Clone, Debug)]
#[must_use = "show with FormUi::within or LabelGrid::begin"]
pub struct LabelGrid {
    id_salt: Id,
    stack: StackBelow,
    row_gap: Option<f32>,
    section_gap: Option<f32>,
    heading_gap: Option<f32>,
    label_gap: Option<f32>,
    label_band: Option<f32>,
    label_width: LabelWidth,
    min_row_height: Option<f32>,
}

impl LabelGrid {
    /// `id_salt` keys the measured label column; stable across passes.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            stack: StackBelow::default(),
            row_gap: None,
            section_gap: None,
            heading_gap: None,
            label_gap: None,
            label_band: None,
            label_width: LabelWidth::default(),
            min_row_height: None,
        }
    }

    /// Width below which labels stack above their controls; default [`StackBelow::FirstBreakpoint`].
    pub fn stack_below(mut self, stack: StackBelow) -> Self {
        self.stack = stack;
        self
    }

    /// Space between rows; default [`FormSpacing::row_gap`](super::FormSpacing::row_gap).
    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "label grid row gap"));
        self
    }

    /// Space above a section heading; default [`FormSpacing::section_gap`](super::FormSpacing::section_gap).
    pub fn section_gap(mut self, gap: f32) -> Self {
        self.section_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "label grid section gap"));
        self
    }

    /// Space under a section heading; default [`FormSpacing::heading_gap`](super::FormSpacing::heading_gap).
    pub fn heading_gap(mut self, gap: f32) -> Self {
        self.heading_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "label grid heading gap"));
        self
    }

    /// Space between the label column and the controls; default [`FormSpacing::label_gap`](super::FormSpacing::label_gap).
    pub fn label_gap(mut self, gap: f32) -> Self {
        self.label_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "label grid label gap"));
        self
    }

    /// Height from a control's top that its label centers on, e.g. a text field's height, so labels of
    /// multiline controls stay at the first line; default the style's interact height.
    pub fn label_band(mut self, height: f32) -> Self {
        self.label_band = Some(crate::kit::sanitize::at_least(height, 0.0.., "label grid label band"));
        self
    }

    /// Least label column width, beyond the widest label's.
    pub fn min_label_width(mut self, width: f32) -> Self {
        let min = crate::kit::sanitize::at_least(width, 0.0.., "label grid min label width");
        self.label_width = LabelWidth::Measured { min };
        self
    }

    /// Label column width regardless of the labels, which wrap within it.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = LabelWidth::Fixed(crate::kit::sanitize::at_least(width, 0.0.., "label grid label width"));
        self
    }

    /// Least height of a side-by-side row, shorter controls keep the top; default
    /// [`FormSpacing::min_row_height`](super::FormSpacing::min_row_height).
    pub fn min_row_height(mut self, height: f32) -> Self {
        self.min_row_height = Some(crate::kit::sanitize::at_least(
            height,
            0.0..,
            "label grid min row height",
        ));
        self
    }

    /// Rows placed by hand, e.g. by a kit's own grid API; [`LabelRows::end`] after the last row.
    pub fn begin<K: FormKit>(self, ui: &MineralUi<'_, K>) -> LabelRows {
        let rt = ui.rt();
        let id = ui.make_persistent_id(self.id_salt);
        let spacing = K::spacing(ui);
        LabelRows {
            rows: FormRows::begin(rt.core(), rt.ctx(), id, ui.available_width(), self.stack),
            row_gap: self.row_gap.unwrap_or(spacing.row_gap),
            section_gap: self.section_gap.unwrap_or(spacing.section_gap),
            heading_gap: self.heading_gap.unwrap_or(spacing.heading_gap),
            label_gap: self.label_gap.unwrap_or(spacing.label_gap),
            label_band: self.label_band.unwrap_or(ui.spacing().interact_size.y),
            label_width: self.label_width,
            min_row_height: self.min_row_height.unwrap_or(spacing.min_row_height),
            after_section: false,
        }
    }
}

impl<K: FormKit> Container<K> for LabelGrid {
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> Response {
        let salt = self.id_salt;
        let mut rows = self.begin(ui);
        let r = ui.push_id(salt, |ui| body(ui, &mut rows)).response;
        rows.end(ui.ctx());
        r
    }
}

/// Rows of a [`LabelGrid`] in one pass.
#[derive(Debug)]
pub struct LabelRows {
    rows: FormRows,
    row_gap: f32,
    section_gap: f32,
    heading_gap: f32,
    label_gap: f32,
    label_band: f32,
    label_width: LabelWidth,
    min_row_height: f32,
    after_section: bool,
}

impl LabelRows {
    /// Places `row`: `render` shows the control, told where its label goes.
    pub fn lay<K: FormKit, R: AsResponse>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> R,
    ) -> R {
        self.lay_cell(ui, row, Cell::new(), render)
    }

    /// [`Self::lay`] sized by `cell`: a [`Cell::span`] above 1 spans both columns, [`Cell::min_height`] replaces
    /// the grid's least row height.
    pub fn lay_cell<K: FormKit, R: AsResponse>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> R,
    ) -> R {
        if cell.column_span() > 1 {
            return self.full(ui, |ui| render(ui, LabelSlot::Own));
        }
        self.space(ui, row);
        let least = cell.least_height().unwrap_or(self.min_row_height);
        match row {
            FormRow::Field { inline: true, .. } => self.inline(ui, least, render),
            FormRow::Field {
                label,
                required,
                disabled,
                ..
            } => self.field(ui, label, required, disabled, least, render),
            _ => render(ui, LabelSlot::Own),
        }
    }

    /// Row spanning both columns, any content.
    pub fn full<K, R>(&mut self, ui: &mut MineralUi<'_, K>, add: impl FnOnce(&mut MineralUi<'_, K>) -> R) -> R {
        self.space(ui, FormRow::Full);
        add(ui)
    }

    /// Stores the measured label column for the next pass.
    pub fn end(self, ctx: &egui::Context) {
        self.rows.end(ctx);
    }

    fn space<K>(&mut self, ui: &mut MineralUi<'_, K>, row: FormRow<'_>) {
        let gap = match row {
            FormRow::Section => self.section_gap,
            _ if self.after_section => self.heading_gap,
            _ => self.row_gap,
        };
        self.after_section = row == FormRow::Section;
        let gap = self.rows.next(gap);
        if gap > 0.0 {
            // egui already spaced the previous row by its item spacing.
            let spaced = ui.spacing().item_spacing.y;
            ui.add_space(gap - spaced);
        }
    }

    fn field<K: FormKit, R: AsResponse>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        label: &str,
        required: bool,
        disabled: bool,
        least: f32,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> R,
    ) -> R {
        self.rows.measure(K::label_size(ui, label, required, f32::INFINITY).x);
        let enabled = |b: UiBuilder| if disabled { b.disabled() } else { b };
        if self.rows.stacked() {
            let name = ui
                .scope_builder(enabled(UiBuilder::new()), |ui| K::label(ui, label, required))
                .inner;
            let r = render(ui, LabelSlot::External);
            r.as_response().clone().labelled_by(name.id);
            return r;
        }
        let total = ui.available_width();
        let label_w = self.label_width.resolve(&self.rows, total, self.label_gap);
        let (slot, row, r) = self.columns(ui, total, label_w, least, |ui| render(ui, LabelSlot::External));
        let size = K::label_size(ui, label, required, label_w);
        let band = row.height().min(self.label_band);
        let top = slot.top() + ((band - size.y) / 2.0).max(0.0);
        let dir = ui.i18n().direction();
        let x = dir.start_x(slot, Rangef::new(0.0, label_w));
        let rect = Rect::from_min_size(pos2(x, top), vec2(label_w, size.y));
        let rt = ui.rt();
        let mut child = ui.new_child(enabled(UiBuilder::new().max_rect(rect).layout(dir.column())));
        let name = K::label(&mut rt.ui(&mut child), label, required);
        r.as_response().clone().labelled_by(name.id);
        r
    }

    fn inline<K, R>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        least: f32,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> R,
    ) -> R {
        if self.rows.stacked() {
            return render(ui, LabelSlot::Own);
        }
        let total = ui.available_width();
        let label_w = self.label_width.resolve(&self.rows, total, self.label_gap);
        self.columns(ui, total, label_w, least, |ui| render(ui, LabelSlot::Own))
            .2
    }

    // Label slot rect, row rect and the control in the column beside the slot.
    fn columns<K, R>(
        &self,
        ui: &mut MineralUi<'_, K>,
        total: f32,
        label_w: f32,
        least: f32,
        render: impl FnOnce(&mut MineralUi<'_, K>) -> R,
    ) -> (Rect, Rect, R) {
        let dir = ui.i18n().direction();
        let gap = self.label_gap;
        let rt = ui.rt();
        let row = ui.allocate_ui_with_layout(vec2(total, 0.0), dir.row().with_cross_align(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_height(least);
            let (slot, _) = ui.allocate_exact_size(vec2(label_w + gap, 0.0), Sense::hover());
            let r = ui
                .allocate_ui_with_layout(vec2(total - label_w - gap, 0.0), dir.column(), |ui| {
                    render(&mut rt.ui(ui))
                })
                .inner;
            (slot, r)
        });
        let (slot, r) = row.inner;
        (slot, row.response.rect, r)
    }
}

impl<K: FormKit> Placement<K> for LabelRows {
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: PlaceRender<'_, K>,
    ) -> Response {
        self.lay_cell(ui, row, cell, render)
    }
}
