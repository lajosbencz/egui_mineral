//! Text inputs: text fields ([m3](https://m3.material.io/components)).

mod chrome;
pub(crate) mod form;
pub(crate) mod text_field;

pub use chrome::{TextField, TextFieldExt};
pub use egui_mineral::text::{TextFieldOutput, TextProps};
pub use form::{FormDialog, FormExt};
pub use text_field::{Elide, TextFieldStyle, TextFieldVariant};
