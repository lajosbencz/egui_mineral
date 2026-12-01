use egui::Response;
use egui_mineral::{
    form::{Container, FormRow, LabelGrid, LabelRows, Placement},
    layout::StackBelow,
    semantic::{KeySalt, KeyedSalt, StableId},
    widget::{AsResponse, MineralUi},
};

use crate::text_inputs::{TextFieldVariant, text_field};
use crate::{Material, MaterialUiExt as _, adaptive};

/// Two-column form: labels in a column as wide as the widest label, controls beside them, section headings
/// and full-width rows; below the first [`layout::breakpoint`](egui_mineral::layout::breakpoint) labels stack
/// above their controls. Each control is labelled by its row label in the accessibility tree. Non-MD3.
#[derive(Clone, Debug)]
#[must_use = "show with FormGrid::show or FormUi::within"]
pub struct FormGrid {
    salt: KeyedSalt,
    stack: StackBelow,
}

impl FormGrid {
    /// Section heading node keys `<id_salt>-<section salt>`.
    pub fn new(id_salt: impl Into<KeyedSalt>) -> Self {
        Self {
            salt: id_salt.into(),
            stack: StackBelow::default(),
        }
    }

    /// Width below which labels stack above their controls; default [`StackBelow::FirstBreakpoint`].
    pub fn stack_below(mut self, stack: StackBelow) -> Self {
        self.stack = stack;
        self
    }

    /// Lays out the rows `add` makes, top to bottom.
    pub fn show<R>(self, ui: &mut MineralUi<'_, Material>, add: impl FnOnce(&mut FormGridUi<'_, '_>) -> R) -> R {
        let rt = ui.rt();
        let grid = self.grid(ui);
        let (r, rows) = ui
            .push_id(self.salt.id_salt(), |ui| {
                let ui = &mut rt.ui(ui);
                let rows = grid.begin(ui);
                let mut grid = FormGridUi {
                    ui,
                    salt: &self.salt,
                    rows,
                };
                let r = add(&mut grid);
                (r, grid.rows)
            })
            .inner;
        rows.end(rt.ctx());
        r
    }

    // Labels in `BodyLarge` ([`FormKit::text`](egui_mineral::form::FormKit::text)), centered on a text field's height.
    fn grid(&self, ui: &MineralUi<'_, Material>) -> LabelGrid {
        LabelGrid::new(self.salt.id_salt())
            .stack_below(self.stack)
            .row_gap(adaptive::grid(2))
            .section_gap(adaptive::grid(6))
            .heading_gap(adaptive::grid(3))
            .label_gap(adaptive::grid(4))
            .label_band(text_field::field_h(ui.density(), TextFieldVariant::Filled, true))
    }
}

/// Grid of form fields, placed with [`FormUi::within`](egui_mineral::form::FormUi::within);
/// [`FormUi::section`](egui_mineral::form::FormUi::section) adds headings.
impl Container<Material> for FormGrid {
    fn contain(
        self,
        ui: &mut MineralUi<'_, Material>,
        body: impl FnOnce(&mut MineralUi<'_, Material>, &mut dyn Placement<Material>),
    ) -> Response {
        self.grid(ui).contain(ui, body)
    }
}

/// Rows of a [`FormGrid`].
#[derive(Debug)]
pub struct FormGridUi<'u, 's> {
    ui: &'u mut MineralUi<'s, Material>,
    salt: &'u KeyedSalt,
    rows: LabelRows,
}

impl<'s> FormGridUi<'_, 's> {
    /// Content between rows, outside the columns.
    pub fn ui(&mut self) -> &mut MineralUi<'s, Material> {
        self.ui
    }

    /// Title small heading spanning both columns; a [`Role::Heading`](egui_mineral::semantic::Role::Heading) node keyed `<grid salt>-<salt>`.
    pub fn section(&mut self, salt: impl KeySalt, title: &str) -> Response {
        let key = StableId::of(self.salt, salt);
        self.rows.lay(self.ui, FormRow::Section, |ui, _| {
            crate::text_inputs::form::heading(ui, key, title)
        })
    }

    /// `label` in the label column, `control` beside it (below when stacked), labelled by it. `control` gets the
    /// label: hide the control's own visible label (`label_visible(false)`) and keep it as its name for agents.
    /// The label centers on a text field's height from the control's top.
    pub fn row<R: AsResponse>(
        &mut self,
        label: &str,
        control: impl FnOnce(&mut MineralUi<'_, Material>, &str) -> R,
    ) -> R {
        let row = FormRow::Field {
            label,
            required: false,
            inline: false,
        };
        self.rows.lay(self.ui, row, |ui, _| control(ui, label))
    }

    /// Row spanning both columns.
    pub fn full<R>(&mut self, add: impl FnOnce(&mut MineralUi<'_, Material>) -> R) -> R {
        self.rows.full(self.ui, add)
    }
}
