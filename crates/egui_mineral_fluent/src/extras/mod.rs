//! Components beyond Fluent UI React v9, built from Fluent tokens ([`Origin::Other`]).
#![cfg_attr(
    feature = "unstable-catalog",
    doc = "",
    doc = "[`Origin::Other`]: crate::catalog::Origin::Other"
)]
#![cfg_attr(
    not(feature = "unstable-catalog"),
    doc = "",
    doc = "[`Origin::Other`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/catalog/enum.Origin.html#variant.Other"
)]

pub(crate) mod command_palette;
pub(crate) mod date_field;
pub(crate) mod form_grid;
pub(crate) mod menu_bar;
pub(crate) mod pagination;
pub(crate) mod split_pane;
pub(crate) mod status_bar;

pub use command_palette::{CommandPalette, CommandPaletteResponse, PaletteCommand};
pub use date_field::DateField;
pub use egui_mineral::date::DateFieldState;
pub use form_grid::{FormGrid, FormGridUi};
pub use menu_bar::{BarMenu, MenuBar, MenuBarResponse};
pub use pagination::Pagination;
pub use split_pane::SplitPane;
pub use status_bar::{StatusBar, StatusBarResponse, StatusItem, StatusProgress};
