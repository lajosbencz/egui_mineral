use crate::Fluent;

/// Locale-ordered segmented date entry in the `Input` chrome.
pub type DateField<'a> = egui_mineral::date::DateField<'a, Fluent>;

crate::inputs::text_field::text_field_ext!(DateField<'_>);
