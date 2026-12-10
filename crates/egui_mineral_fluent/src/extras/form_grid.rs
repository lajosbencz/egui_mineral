use egui::Response;
use egui_mineral::{
    form::{Container, FormKit, FormRow, LabelGrid, Placement},
    layout::{FormRows, LabelWidth, StackBelow},
    semantic::{KeySalt, KeyedSalt, StableId},
    widget::MineralUi,
};

use crate::Fluent;
use crate::inputs::{Field, FieldContext, FieldResponse};
use crate::spec::tokens::geometry as g;

/// Two-column form: horizontal [`Field`]s whose label column is as wide as the widest label, section
/// headings and full-width rows; below the first [`layout::breakpoint`](egui_mineral::layout::breakpoint)
/// fields turn vertical. Not in Fluent (docs/divergences.md).
#[derive(Clone, Debug)]
#[must_use = "show with FormGrid::show or FormUi::within"]
pub struct FormGrid {
    salt: KeyedSalt,
    stack: StackBelow,
    label_width: LabelWidth,
    min_row_height: Option<f32>,
}

impl FormGrid {
    /// Section heading node keys `<id_salt>-<section salt>`.
    pub fn new(id_salt: impl Into<KeyedSalt>) -> Self {
        Self {
            salt: id_salt.into(),
            stack: StackBelow::default(),
            label_width: LabelWidth::default(),
            min_row_height: None,
        }
    }

    /// Width below which labels stack above their controls; default [`StackBelow::FirstBreakpoint`].
    pub fn stack_below(mut self, stack: StackBelow) -> Self {
        self.stack = stack;
        self
    }

    /// Least label column width, beyond the widest label's.
    pub fn min_label_width(mut self, width: f32) -> Self {
        self.label_width = LabelWidth::Measured {
            min: egui_mineral::kit::sanitize::at_least(width, 0.0.., "form grid min label width"),
        };
        self
    }

    /// Label column width regardless of the labels, which wrap within it.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = LabelWidth::Fixed(egui_mineral::kit::sanitize::at_least(
            width,
            0.0..,
            "form grid label width",
        ));
        self
    }

    /// Least height of a side-by-side row, shorter controls keep the top; default
    /// [`FormSpacing::min_row_height`](egui_mineral::form::FormSpacing::min_row_height).
    pub fn min_row_height(mut self, height: f32) -> Self {
        self.min_row_height = Some(egui_mineral::kit::sanitize::at_least(
            height,
            0.0..,
            "form grid min row height",
        ));
        self
    }

    /// Lays out the rows `add` makes, top to bottom.
    pub fn show<R>(self, ui: &mut MineralUi<'_, Fluent>, add: impl FnOnce(&mut FormGridUi<'_, '_>) -> R) -> R {
        let rt = ui.rt();
        let id = ui.make_persistent_id(self.salt.id_salt());
        let rows = FormRows::begin(rt.core(), rt.ctx(), id, ui.available_width(), self.stack);
        let min_row_height = self
            .min_row_height
            .unwrap_or_else(|| <Fluent as FormKit>::spacing(ui).min_row_height);
        let (r, rows) = ui
            .push_id(self.salt.id_salt(), |ui| {
                let mut grid = FormGridUi {
                    ui: &mut rt.ui(ui),
                    salt: &self.salt,
                    place: GridPlacement {
                        rows,
                        width: self.label_width,
                        min_row_height,
                    },
                };
                let r = add(&mut grid);
                (r, grid.place.rows)
            })
            .inner;
        rows.end(rt.ctx());
        r
    }
}

/// Grid of form fields, placed with [`FormUi::within`](egui_mineral::form::FormUi::within): a
/// [`LabelGrid`] with the kit's [`FormSpacing`](egui_mineral::form::FormSpacing) and field labels;
/// [`FormUi::section`](egui_mineral::form::FormUi::section) adds headings.
impl Container<Fluent> for FormGrid {
    fn contain(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        body: impl FnOnce(&mut MineralUi<'_, Fluent>, &mut dyn Placement<Fluent>),
    ) -> Response {
        let grid = LabelGrid::new(self.salt.id_salt()).stack_below(self.stack);
        let grid = match self.min_row_height {
            Some(h) => grid.min_row_height(h),
            None => grid,
        };
        match self.label_width {
            LabelWidth::Measured { min } => grid.min_label_width(min),
            LabelWidth::Fixed(w) => grid.label_width(w),
        }
        .contain(ui, body)
    }
}

/// Rows of a [`FormGrid`].
#[derive(Debug)]
pub struct FormGridUi<'u, 's> {
    ui: &'u mut MineralUi<'s, Fluent>,
    salt: &'u KeyedSalt,
    place: GridPlacement,
}

impl<'s> FormGridUi<'_, 's> {
    /// Content between rows, outside the columns.
    pub fn ui(&mut self) -> &mut MineralUi<'s, Fluent> {
        self.ui
    }

    /// `subtitle2` heading spanning both columns; a [`Role::Heading`](egui_mineral::semantic::Role::Heading) node
    /// keyed `<grid salt>-<salt>`.
    pub fn section(&mut self, salt: impl KeySalt, title: &str) -> Response {
        let key = StableId::of(self.salt, salt);
        self.place.lay(self.ui, FormRow::Section, |ui, _| {
            crate::inputs::form::heading(ui, key, title)
        })
    }

    /// `field` laid out horizontally in the grid's label column, vertically when stacked.
    pub fn field<R>(
        &mut self,
        field: Field,
        add: impl FnOnce(&mut MineralUi<'_, Fluent>, FieldContext) -> R,
    ) -> FieldResponse<R> {
        let (label, required) = field.row_label();
        let row = FormRow::Field {
            label: &label,
            required,
            inline: false,
            disabled: false,
        };
        self.place.lay(self.ui, row, |ui, column| {
            let field = match column {
                Some(w) => field.axis(egui_mineral::layout::Axis::Horizontal).label_width(w),
                None => field,
            };
            field.show(ui, add)
        })
    }

    /// Row spanning both columns.
    pub fn full<R>(&mut self, add: impl FnOnce(&mut MineralUi<'_, Fluent>) -> R) -> R {
        self.place.lay(self.ui, FormRow::Full, |ui, _| add(ui))
    }
}

#[derive(Debug)]
struct GridPlacement {
    rows: FormRows,
    width: LabelWidth,
    min_row_height: f32,
}

impl GridPlacement {
    // `render` gets the label column width, gap included, for a field beside it.
    fn lay<R>(
        &mut self,
        ui: &mut MineralUi<'_, Fluent>,
        row: FormRow<'_>,
        render: impl FnOnce(&mut MineralUi<'_, Fluent>, Option<f32>) -> R,
    ) -> R {
        let gap = if row == FormRow::Section {
            g::SPACING_VERTICAL_XXL
        } else {
            g::SPACING_VERTICAL_M
        };
        ui.add_space(self.rows.next(gap));
        let FormRow::Field {
            label,
            required,
            inline,
            ..
        } = row
        else {
            return render(ui, None);
        };
        if !inline {
            self.rows.measure(Field::natural_label_width(ui, label, required));
        }
        if self.rows.stacked() {
            return render(ui, None);
        }
        let gap = Field::label_gap(ui);
        let width = self.width.resolve(&self.rows, ui.available_width(), gap) + gap;
        let rt = ui.rt();
        let min_h = self.min_row_height;
        ui.scope(|ui| {
            ui.set_min_height(min_h);
            render(&mut rt.ui(ui), Some(width))
        })
        .inner
    }
}
