use crate::Material;
use crate::text_inputs::{TextFieldExt, TextFieldVariant};

/// Locale-ordered segmented date entry; non-MD3. Kit look setters (`variant`, `text_style`) come from [`TextFieldExt`](crate::text_inputs::TextFieldExt).
pub type DateField<'a> = egui_mineral::date::DateField<'a, Material>;

pub use egui_mineral::date::DateFieldState;

impl TextFieldExt for DateField<'_> {
    fn variant(mut self, variant: TextFieldVariant) -> Self {
        self.style_mut().variant = variant;
        self
    }

    fn text_style(mut self, text_style: crate::spec::TypeScale) -> Self {
        self.style_mut().text_style = Some(text_style);
        self
    }
}
