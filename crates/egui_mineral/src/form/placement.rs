use egui::{Align, Id, Rangef, Rect, Sense, UiBuilder, pos2, vec2};

use super::{FormKit, Label, TextRole};

use crate::i18n::DirectionExt as _;
use crate::{perf, widget::MineralUi};

/// Where a field shows its label, as its [`Placement`] decides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelSlot {
    /// Field shows its own label, as outside any placement.
    #[default]
    Own,
    /// Shown by the placement: the field hides its visible label and keeps it as its accessible name.
    External,
}

/// What a child of a [`Placement`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormRow<'a> {
    /// Field or control named by `label`; `required` adds the kit's required mark where the placement draws it.
    Field {
        /// Visible label.
        label: &'a str,
        /// Required field.
        required: bool,
        /// Drawn beside the control by the widget ([`FieldWidget::inline_label`](super::FieldWidget::inline_label)):
        /// label columns leave it out of their width.
        inline: bool,
        /// Disabled ([`FieldCtx::disabled`](super::FieldCtx::disabled)): the placement greys the label it draws.
        disabled: bool,
    },
    /// Heading of the rows that follow.
    Section,
    /// Content spanning the container, e.g. a nested container.
    Full,
}

/// Size and alignment of one child in its container, set with [`FormUi::cell`](super::FormUi::cell) before
/// placing it; containers ignore what does not apply to them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[must_use]
pub struct Cell {
    stretch: f32,
    width: Option<f32>,
    align: Option<Align>,
    // 0 and 1 are one column.
    span: usize,
    min_height: Option<f32>,
}

impl Cell {
    /// Natural size, container alignment.
    pub const fn new() -> Self {
        Self {
            stretch: 0.0,
            width: None,
            align: None,
            span: 1,
            min_height: None,
        }
    }

    /// Share of the space a [`Row`] has left after its other children, by weight; values that are not finite
    /// and > 0 keep the natural width.
    pub fn stretch(mut self, weight: f32) -> Self {
        self.stretch = if weight.is_finite() && weight > 0.0 {
            weight
        } else {
            0.0
        };
        self
    }

    /// Fixed width in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = (width.is_finite() && width >= 0.0).then_some(width);
        self
    }

    /// Cross-axis alignment: vertical in a [`Row`], horizontal in a [`Column`].
    pub const fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Columns the child covers in a [`Table`], clamped to those left in its row; above 1 in a
    /// [`LabelGrid`](super::LabelGrid), both columns. Default 1.
    pub const fn span(mut self, columns: usize) -> Self {
        self.span = columns;
        self
    }

    /// Least height of the child's row in place of its container's `min_row_height`, e.g. one text line for a
    /// read-out among editors; in a [`Table`] row, the tallest of its cells'.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(crate::kit::sanitize::at_least(height, 0.0.., "cell min height"));
        self
    }

    /// Value of [`Self::min_height`].
    pub fn least_height(&self) -> Option<f32> {
        self.min_height
    }

    /// Value of [`Self::span`], at least 1.
    pub fn column_span(&self) -> usize {
        self.span.max(1)
    }

    /// Value of [`Self::stretch`]; 0 for natural width.
    pub fn stretch_weight(&self) -> f32 {
        self.stretch
    }

    /// Value of [`Self::width`].
    pub fn fixed_width(&self) -> Option<f32> {
        self.width
    }

    /// Value of [`Self::align`].
    pub fn alignment(&self) -> Option<Align> {
        self.align
    }
}

/// Child renderer handed to [`Placement::place`].
pub type PlaceRender<'r, K> = Box<dyn FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> egui::Response + 'r>;

/// Lays out the children of a [`Container`], e.g. a kit's two-column form grid.
pub trait Placement<K> {
    /// Places one `row` sized by `cell` in `ui`: `render` shows it in the ui the placement gives it, told where
    /// its label goes.
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: PlaceRender<'_, K>,
    ) -> egui::Response;

    /// Ends the row in progress, e.g. a [`Table`] row; placements without rows ignore it.
    fn end_row(&mut self, _ui: &mut MineralUi<'_, K>) {}
}

/// Box of form content, shown with [`FormUi::within`](super::FormUi::within): it opens its `Ui` and lays out
/// the children `body` places through the [`Placement`] it hands over.
pub trait Container<K> {
    /// Shows the container in `ui`; calls `body` at most once, not at all while it shows no content (a closed
    /// dialog).
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> egui::Response;
}

/// Children side by side in the reading direction. A child sized by [`Cell::width`] keeps it, one sized by
/// [`Cell::stretch`] shares the width left after the others by weight, the others keep their natural width
/// from the previous pass; children center on the tallest one of the previous pass unless [`Cell::align`].
/// The first show discards to measure.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Row {
    id_salt: Id,
    gap: Option<f32>,
}

impl Row {
    /// `id_salt` keys the measured sizes; stable across passes.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            gap: None,
        }
    }

    /// Space between children; default [`FormSpacing::gap`](super::FormSpacing::gap).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "form container gap"));
        self
    }
}

// Per child of the previous pass: width taken without stretching (0 for stretched children) and stretch weight.
#[derive(Clone, Debug, Default, PartialEq)]
struct RowMemo {
    children: Vec<(f32, f32)>,
    height: f32,
}

impl crate::kit::state::TempState for RowMemo {}

struct RowPlacement {
    now: RowMemo,
    height: f32,
    // Width the stretched children share and their total weight, from the previous pass.
    spare: f32,
    weights: f32,
}

impl<K: FormKit> Container<K> for Row {
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> egui::Response {
        use crate::kit::state::TempState as _;
        let id = ui.scope_id().with(self.id_salt).with("mineral::form_row");
        let ctx = ui.ctx().clone();
        let last = perf::size_or_discard(&ctx, id).and_then(|_| RowMemo::try_load(&ctx, id));
        let gap = self.gap.unwrap_or_else(|| K::spacing(ui).gap);
        let width = ui.available_size_before_wrap().x;
        let (spare, weights, height) = last.as_ref().map_or((0.0, 0.0, ui.spacing().interact_size.y), |m| {
            let taken: f32 = m.children.iter().map(|c| c.0).sum();
            #[expect(clippy::cast_precision_loss, reason = "child counts are small")]
            let gaps = gap * m.children.len().saturating_sub(1) as f32;
            let weights = m.children.iter().map(|c| c.1).sum();
            ((width - taken - gaps).max(0.0), weights, m.height)
        });
        let layout = ui.i18n().direction().row().with_cross_align(Align::Center);
        let out = ui.allocate_ui_with_layout(vec2(width, height), layout, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let mut place = RowPlacement {
                now: RowMemo::default(),
                height,
                spare,
                weights,
            };
            body(ui, &mut place);
            place.now
        });
        let mut now = out.inner;
        now.height = out.response.rect.height();
        if last.as_ref() != Some(&now) {
            perf::store_size(&ctx, id, vec2(width, now.height));
            now.store(&ctx, id);
        }
        out.response
    }
}

impl<K> Placement<K> for RowPlacement {
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        _row: FormRow<'_>,
        cell: Cell,
        render: PlaceRender<'_, K>,
    ) -> egui::Response {
        let stretched = cell.width.is_none() && cell.stretch > 0.0;
        let width = match cell.width {
            Some(w) => w,
            None if stretched => self.spare * cell.stretch / self.weights.max(cell.stretch),
            None => ui.available_size_before_wrap().x,
        };
        let layout = ui
            .i18n()
            .direction()
            .row()
            .with_cross_align(cell.align.unwrap_or(Align::Center))
            .with_main_justify(stretched || cell.width.is_some());
        let rt = ui.rt();
        let out = ui.allocate_ui_with_layout(vec2(width, self.height), layout, |ui| {
            if stretched || cell.width.is_some() {
                ui.set_min_width(width);
            }
            render(&mut rt.ui(ui), LabelSlot::Own)
        });
        let taken = if stretched { 0.0 } else { out.response.rect.width() };
        let weight = if stretched { cell.stretch } else { 0.0 };
        self.now.children.push((taken, weight));
        out.inner
    }
}

/// Children top to bottom, [`Cell::align`] across, [`Cell::width`] or the full width.
#[derive(Clone, Copy, Debug, Default)]
#[must_use]
pub struct Column {
    gap: Option<f32>,
    min_row_height: Option<f32>,
}

impl Column {
    /// Style item spacing between children.
    pub const fn new() -> Self {
        Self {
            gap: None,
            min_row_height: None,
        }
    }

    /// Space between children; default [`FormSpacing::row_gap`](super::FormSpacing::row_gap).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "form container gap"));
        self
    }

    /// Least height of a field child, shorter controls keep the top; default
    /// [`FormSpacing::min_row_height`](super::FormSpacing::min_row_height).
    pub fn min_row_height(mut self, height: f32) -> Self {
        self.min_row_height = Some(crate::kit::sanitize::at_least(
            height,
            0.0..,
            "form column min row height",
        ));
        self
    }
}

struct ColumnPlacement {
    min_row_height: f32,
}

impl<K: FormKit> Container<K> for Column {
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> egui::Response {
        let layout = ui.i18n().direction().column();
        let spacing = K::spacing(ui);
        let gap = self.gap.unwrap_or(spacing.row_gap);
        let mut place = ColumnPlacement {
            min_row_height: self.min_row_height.unwrap_or(spacing.min_row_height),
        };
        ui.with_layout(layout, |ui| {
            ui.spacing_mut().item_spacing.y = gap;
            body(ui, &mut place);
        })
        .response
    }
}

impl<K> Placement<K> for ColumnPlacement {
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: PlaceRender<'_, K>,
    ) -> egui::Response {
        let min_h = match (cell.min_height, row) {
            (Some(h), _) => h,
            (None, FormRow::Field { .. }) => self.min_row_height,
            (None, _) => 0.0,
        };
        if cell.width.is_none() && cell.align.is_none() && min_h <= 0.0 {
            return render(ui, LabelSlot::Own);
        }
        let width = cell.width.unwrap_or_else(|| ui.available_width());
        let dir = ui.i18n().direction();
        let layout = dir.column().with_cross_align(cell.align.unwrap_or(Align::Min));
        let rt = ui.rt();
        ui.allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            if cell.width.is_some() {
                ui.set_min_width(width);
            }
            ui.set_min_height(min_h);
            render(&mut rt.ui(ui), LabelSlot::Own)
        })
        .inner
    }
}

/// Grid of columns under their headings: children fill it row by row, one cell each, and show their labels only
/// as names ([`LabelSlot::External`]). A row ends at [`FormUi::end_row`](super::FormUi::end_row) (each item of a
/// [`ListControls::cells`](super::ListControls::cells) list) or after [`Self::columns`] cells. Headings are
/// [`Self::heading`]s, else the labels of the first row's fields; a table without rows draws nothing. A column is
/// as wide as its widest cell of the previous pass, a [`Cell::width`] or, with a [`Cell::stretch`] child, a share
/// of the width left by weight. Cells align to the top. The first show discards to measure.
#[derive(Clone, Debug)]
#[must_use]
pub struct Table {
    id_salt: Id,
    // Per column; `None` takes the first row's field label.
    headings: Vec<Option<Label>>,
    columns: Option<usize>,
    gap: Option<f32>,
    row_gap: Option<f32>,
    heading_gap: Option<f32>,
    min_row_height: Option<f32>,
}

impl Table {
    /// `id_salt` keys the measured columns; stable across passes.
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            headings: Vec::new(),
            columns: None,
            gap: None,
            row_gap: None,
            heading_gap: None,
            min_row_height: None,
        }
    }

    /// Heading of `column` (from 0, in reading order) instead of its first row's field label.
    pub fn heading(mut self, column: usize, heading: impl Into<Label>) -> Self {
        if self.headings.len() <= column {
            self.headings.resize(column + 1, None);
        }
        if let Some(h) = self.headings.get_mut(column) {
            *h = Some(heading.into());
        }
        self
    }

    /// Headings of every column in reading order; also the column count unless [`Self::columns`] is set.
    pub fn headings(mut self, headings: impl IntoIterator<Item = impl Into<Label>>) -> Self {
        self.headings = headings.into_iter().map(|h| Some(h.into())).collect();
        self.columns.get_or_insert(self.headings.len());
        self
    }

    /// Cells per row: a row ends after `columns` cells without [`FormUi::end_row`](super::FormUi::end_row);
    /// default [`Self::headings`]' count, else rows end only there.
    pub const fn columns(mut self, columns: usize) -> Self {
        self.columns = Some(columns);
        self
    }

    /// Space between columns; default [`FormSpacing::gap`](super::FormSpacing::gap).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "form container gap"));
        self
    }

    /// Space between rows; default [`FormSpacing::row_gap`](super::FormSpacing::row_gap).
    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "form table row gap"));
        self
    }

    /// Space under the heading row; default [`FormSpacing::heading_gap`](super::FormSpacing::heading_gap).
    pub fn heading_gap(mut self, gap: f32) -> Self {
        self.heading_gap = Some(crate::kit::sanitize::at_least(gap, 0.0.., "form table heading gap"));
        self
    }

    /// Least height of a row under the headings, shorter cells keep the top; default
    /// [`FormSpacing::min_row_height`](super::FormSpacing::min_row_height).
    pub fn min_row_height(mut self, height: f32) -> Self {
        self.min_row_height = Some(crate::kit::sanitize::at_least(
            height,
            0.0..,
            "form table min row height",
        ));
        self
    }
}

// Per column of the previous pass: widest unstretched cell, largest stretch weight and the first row's field label.
#[derive(Clone, Debug, Default, PartialEq)]
struct TableMemo {
    widths: Vec<f32>,
    weights: Vec<f32>,
    labels: Vec<String>,
    empty: bool,
}

impl crate::kit::state::TempState for TableMemo {}

struct TablePlacement {
    span: Rangef,
    // Reading-order offset and width of each column.
    columns: Vec<(f32, f32)>,
    column: usize,
    top: f32,
    height: f32,
    // Bottom of the last ended row.
    bottom: f32,
    row_gap: f32,
    min_row_height: f32,
    // Tallest `Cell::min_height` in the row in progress.
    row_least: Option<f32>,
    // Gap after the row in progress while it is the heading row.
    heading_gap: Option<f32>,
    // Cells per row; `None` ends rows only at `end_row`.
    per_row: Option<usize>,
    // Body rows ended so far; `None` while placing the headings.
    rows: Option<usize>,
    now: TableMemo,
}

impl TablePlacement {
    fn cell<K>(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: impl FnOnce(&mut MineralUi<'_, K>, LabelSlot) -> egui::Response,
    ) -> egui::Response {
        let c = self.column;
        let span = cell.column_span().min(self.columns.len().saturating_sub(c)).max(1);
        if self.rows == Some(0) {
            if self.now.labels.len() < c + span {
                self.now.labels.resize(c + span, String::new());
            }
            if let (
                FormRow::Field {
                    label, inline: false, ..
                },
                Some(l),
            ) = (row, self.now.labels.get_mut(c))
            {
                label.clone_into(l);
            }
        }
        let (offset, width) = self.columns.get(c).copied().unwrap_or((0.0, 0.0));
        let spanned = span > 1;
        let stretched = cell.width.is_none() && cell.stretch > 0.0;
        let sized = spanned || stretched || cell.width.is_some();
        // Natural cells may take the rest of the row; the widest of them sets the column next pass.
        let width = match cell.width {
            Some(w) => w,
            None if spanned => self.columns.get(c + span - 1).map_or(width, |(o, w)| o + w - offset),
            None if stretched => width,
            None => (self.span.span() - offset).max(width),
        };
        let dir = ui.i18n().direction();
        let x = dir.span_x(self.span, Rangef::new(offset, offset + width));
        let rect = Rect::from_min_size(pos2(x, self.top), vec2(width, f32::INFINITY));
        let layout = dir
            .row()
            .with_cross_align(cell.align.unwrap_or(Align::Min))
            .with_main_justify(sized);
        let rt = ui.rt();
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
        if sized {
            child.set_min_width(width);
        }
        let slot = if matches!(row, FormRow::Field { inline: true, .. }) {
            LabelSlot::Own
        } else {
            LabelSlot::External
        };
        let r = render(&mut rt.ui(&mut child), slot);
        let used = child.min_rect();
        if self.now.widths.len() < c + span {
            self.now.widths.resize(c + span, 0.0);
            self.now.weights.resize(c + span, 0.0);
        }
        // A spanning cell sizes no single column.
        if let (false, Some(w), Some(weight)) = (spanned, self.now.widths.get_mut(c), self.now.weights.get_mut(c)) {
            if stretched {
                *weight = weight.max(cell.stretch);
            } else {
                *w = w.max(used.width());
            }
        }
        self.height = self.height.max(used.height());
        if let Some(h) = cell.min_height {
            self.row_least = Some(self.row_least.map_or(h, |l| l.max(h)));
        }
        self.column += span;
        if self.per_row.is_some_and(|n| self.column >= n) {
            self.close_row();
        }
        r
    }

    // Rows are placed by hand so the gaps are the table's; `finish` allocates them at once.
    fn close_row(&mut self) {
        if self.column == 0 {
            return;
        }
        // `rows` is `None` while the heading row is in progress.
        let own = self.row_least.take();
        let least = if self.rows.is_some() {
            own.unwrap_or(self.min_row_height)
        } else {
            0.0
        };
        self.bottom = self.top + self.height.max(least);
        self.top = self.bottom + self.heading_gap.take().unwrap_or(self.row_gap);
        self.height = 0.0;
        self.column = 0;
        if let Some(rows) = &mut self.rows {
            *rows += 1;
        }
    }

    fn finish(&mut self, ui: &mut egui::Ui, top: f32) {
        self.close_row();
        ui.allocate_rect(
            Rect::from_x_y_ranges(self.span, top..=self.bottom.max(top)),
            Sense::hover(),
        );
    }
}

impl<K: FormKit> Container<K> for Table {
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> egui::Response {
        use crate::kit::state::TempState as _;
        let id = ui.scope_id().with(self.id_salt).with("mineral::form_table");
        let ctx = ui.ctx().clone();
        let last = perf::size_or_discard(&ctx, id).and_then(|_| TableMemo::try_load(&ctx, id));
        let spacing = K::spacing(ui);
        let gap = self.gap.unwrap_or(spacing.gap);
        let row_gap = self.row_gap.unwrap_or(spacing.row_gap);
        let area = ui.available_rect_before_wrap();
        let labels = last.as_ref().map_or(&[][..], |m| &m.labels[..]);
        let headings: Vec<String> = (0..self.headings.len().max(labels.len()))
            .map(|c| match self.headings.get(c) {
                Some(Some(h)) => h.text(ui.i18n()),
                _ => labels.get(c).cloned().unwrap_or_default(),
            })
            .collect();
        let per_row = self.columns;
        let empty = last.as_ref().is_none_or(|m| m.empty);
        let count = per_row
            .or_else(|| last.as_ref().map(|m| m.widths.len()))
            .unwrap_or(0)
            .max(headings.len())
            .max(1);
        #[expect(clippy::cast_precision_loss, reason = "column counts are small")]
        let gaps = gap * (count - 1) as f32;
        let widths: Vec<f32> = match &last {
            Some(m) => {
                let taken: f32 = m
                    .widths
                    .iter()
                    .zip(&m.weights)
                    .filter(|(_, w)| **w <= 0.0)
                    .map(|(x, _)| *x)
                    .sum();
                let weights: f32 = m.weights.iter().sum();
                let spare = (area.width() - taken - gaps).max(0.0);
                (0..count)
                    .map(|c| match (m.widths.get(c), m.weights.get(c)) {
                        (_, Some(w)) if *w > 0.0 => spare * w / weights,
                        (Some(x), _) => *x,
                        _ => 0.0,
                    })
                    .collect()
            }
            #[expect(clippy::cast_precision_loss, reason = "column counts are small")]
            None => vec![((area.width() - gaps) / count as f32).max(0.0); count],
        };
        let mut offset = 0.0;
        let columns = widths
            .iter()
            .map(|w| {
                let c = (offset, *w);
                offset += w + gap;
                c
            })
            .collect();
        let heading_gap = self.heading_gap.unwrap_or(spacing.heading_gap);
        let out = ui.scope(|ui| {
            let top = ui.cursor().top();
            let mut place = TablePlacement {
                span: area.x_range(),
                columns,
                column: 0,
                top,
                height: 0.0,
                bottom: top,
                row_gap,
                min_row_height: self.min_row_height.unwrap_or(spacing.min_row_height),
                row_least: None,
                heading_gap: None,
                per_row,
                rows: None,
                now: TableMemo::default(),
            };
            if !empty && headings.iter().any(|h| !h.is_empty()) {
                place.heading_gap = Some(heading_gap);
                for heading in &headings {
                    place.cell(ui, FormRow::Full, Cell::new(), |ui, _| {
                        K::text(ui, heading, TextRole::Heading)
                    });
                }
                place.close_row();
            }
            place.rows = Some(0);
            body(ui, &mut place);
            place.finish(ui, top);
            place.now.empty = place.rows == Some(0);
            place.now
        });
        let now = out.inner;
        if last.as_ref().is_some_and(|m| m.empty != now.empty) {
            ctx.request_discard("form table headings shown or hidden");
        }
        if last.as_ref() != Some(&now) {
            perf::store_size(&ctx, id, out.response.rect.size());
            now.store(&ctx, id);
        }
        out.response
    }
}

impl<K> Placement<K> for TablePlacement {
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        cell: Cell,
        render: PlaceRender<'_, K>,
    ) -> egui::Response {
        self.cell(ui, row, cell, render)
    }

    fn end_row(&mut self, _ui: &mut MineralUi<'_, K>) {
        self.close_row();
    }
}
