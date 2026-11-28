use std::{fmt, hash::Hash};

/// Salt source: any `Hash + Debug` value (`"save"`, `("row", 3)`, `42usize`); egui accepts the same values.
pub trait AsSalt: Hash + fmt::Debug {}

impl<T: Hash + fmt::Debug + ?Sized> AsSalt for T {}

/// Hash of a salt source, the same on every run and target: ahash with fixed seeds, as egui's `IdSalt`. Toolkit
/// ids derive from it by hashing it as a salt.
#[derive(Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Salt(u64);

impl Salt {
    /// Hash of `source`.
    pub fn new(source: impl AsSalt) -> Self {
        Self(ahash::RandomState::with_seeds(5, 6, 7, 8).hash_one(&source))
    }

    /// Hash value.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Debug for Salt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "salt_{:016X}", self.0)
    }
}
