use crate::inputs::{InputAppearance, TextFieldExt};
use crate::{Fluent, Size};

/// Locale-ordered segmented date entry in the `Input` chrome.
pub type DateField<'a> = egui_mineral::date::DateField<'a, Fluent>;

impl TextFieldExt for DateField<'_> {
    fn appearance(mut self, appearance: InputAppearance) -> Self {
        self.style_mut().appearance = appearance;
        self
    }

    fn size(mut self, size: Size) -> Self {
        self.style_mut().size = size;
        self
    }
}
