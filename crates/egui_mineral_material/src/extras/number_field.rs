use egui::{Response, UiBuilder};
use egui_mineral::{
    number::{NumberChrome, StepButton, StepLayout},
    range::Numeric,
    widget::MineralUi,
};

use crate::actions::IconButton;
use crate::text_inputs::{TextFieldExt, TextFieldStyle, text_field::FieldChrome, text_field::WithChrome};
use crate::{Material, MaterialExt as _, MaterialUiExt as _};

/// Numeric field with stepper, range and locale formatting over any [`Numeric`]; non-MD3. Decrement and
/// increment icon buttons sit beside the field. Kit look setters (`variant`, `text_style`) come from [`TextFieldExt`](crate::text_inputs::TextFieldExt).
pub type NumberField<'a, N = f64> = egui_mineral::number::NumberField<'a, Material, N>;

pub use egui_mineral::number::NumberFieldOutput;

impl NumberChrome for Material {
    fn step_layout(ui: &MineralUi<'_, Self>, _: &TextFieldStyle) -> StepLayout {
        StepLayout::Beside {
            size: IconButton::new("step", ui.icons().add, "").footprint(ui.density()),
            gap: crate::adaptive::grid(1),
        }
    }

    fn step_button(ui: &mut MineralUi<'_, Self>, b: StepButton<'_, Self>) -> Response {
        let icon = if b.up { ui.icons().add } else { ui.icons().remove };
        let button = IconButton::new(b.salt, icon, b.name)
            .agent_key(b.key)
            .disabled(b.disabled);
        let rt = ui.rt();
        ui.scope_builder(UiBuilder::new().max_rect(b.rect), |ui| {
            rt.ui(ui).mineral(button).response().clone()
        })
        .inner
    }
}

impl<N: Numeric> TextFieldExt for NumberField<'_, N> {
    fn variant(mut self, variant: crate::text_inputs::TextFieldVariant) -> Self {
        self.style_mut().variant = variant;
        self
    }

    fn text_style(mut self, text_style: crate::spec::TypeScale) -> Self {
        self.style_mut().text_style = Some(text_style);
        self
    }
}

impl<N: Numeric> WithChrome for NumberField<'_, N> {
    fn chrome(self, chrome: FieldChrome) -> Self {
        self.style(chrome.style).dress(chrome.dress)
    }
}
