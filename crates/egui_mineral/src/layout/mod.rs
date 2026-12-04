//! In-UI flexbox/grid uses `egui_taffy` (re-exported as [`flex`], with its `taffy`; wrapping rows of widgets:
//! [`Flow`]).

mod axis;
mod child;
mod constraints;
mod flow;
mod form_rows;
mod fraction;
mod label_column;
mod zones;

pub use axis::{Axis, Edge};
pub use child::{ChildResponse, child};
pub use constraints::Constraints;
pub use flow::{Flow, FlowItems};
pub use form_rows::{FormRows, LabelWidth, StackBelow};
pub use fraction::Fraction;
pub use label_column::LabelColumn;
pub use zones::{Measure, MinTarget, TargetPolicy, Zones, breakpoint, safe_area};

pub use egui_taffy as flex;

/// Part of an overflowing one-line text replaced by an ellipsis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Elide {
    /// Cuts the end: `/home/user/pro...`.
    #[default]
    End,
    /// Cuts the middle: `/home/...ts/a.png`.
    Middle,
    /// Cuts the start, keeping e.g. a file name: `...shots/a.png`.
    Start,
}
