//! Id salts and their agent keys: [`KeyedSalt`] pairs a [`Salt`] hash with the normalized key text agents address
//! a widget by.

mod key;
mod salt;

pub use egui_mineral_macros::KeySalt;
pub use key::{AgentKey, DisplaySalt, KeyKind, KeyParts, KeySalt, KeyedSalt, StableId};
pub use salt::{AsSalt, Salt};

/// Value, bounds and step of a ranged node.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct NumericRange {
    /// Current value within `min..=max`.
    pub value: f64,
    /// Lower bound, inclusive.
    pub min: f64,
    /// Upper bound, inclusive.
    pub max: f64,
    /// Increment of AccessKit `Increment`/`Decrement`; `None` when continuous.
    pub step: Option<f64>,
}
