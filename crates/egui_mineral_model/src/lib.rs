//! Toolkit-free model layer of [egui_mineral](https://crates.io/crates/egui_mineral): form declarations and
//! validation ([`form`]), message ids and locale formatting ([`i18n`]), id salts and agent keys ([`semantic`]),
//! selections ([`select`]) and numeric ranges ([`range`]). `egui_mineral` re-exports each module at the same path:
//! crates that must not depend on a UI toolkit (domain types, servers, tests) declare their forms here, and the UI
//! renders them.
//!
//! Features (default on): `icu`, ICU4X locale formatting (else [`AsciiFormat`](i18n::AsciiFormat)); `fluent`, Fluent
//! catalogs read by [`I18n`](i18n::I18n) (else messages resolve through the app's
//! [`Localizer`](i18n::Localizer) only). `default-features = false` keeps a domain crate to form declarations and
//! validation.
//!
//! `#[derive(Form)]` keys the fields and checks them; [`VisitFields`](form::VisitFields) walks them for any
//! consumer, here one listing labels:
//!
//! ```
//! use egui_mineral_model::{
//!     form::{FieldKey, FieldKind, FieldValue, Form, FormModel, MinLength, VisitField, VisitFields},
//!     i18n::{AsciiFormat, I18n, locale},
//! };
//!
//! #[derive(Default, Form)]
//! struct Signup {
//!     #[form(required)]
//!     name: String,
//!     #[form(label = "Password", check = MinLength(8))]
//!     secret: String,
//! }
//!
//! struct Labels<'a, T> {
//!     value: &'a T,
//!     i18n: &'a I18n,
//!     out: Vec<String>,
//! }
//!
//! impl<T: FormModel<Context = ()>, V: FieldValue, Kd: FieldKind<V>> VisitField<T, V, Kd> for Labels<'_, T> {
//!     fn visit_field(&mut self, key: FieldKey<T, V, Kd>) {
//!         self.out.push(key.spec(self.value, &()).label().text(self.i18n));
//!     }
//! }
//!
//! let i18n = I18n::with_format(locale!("en-US"), AsciiFormat::default(), &[])?;
//! let value = Signup::default();
//! let mut labels = Labels { value: &value, i18n: &i18n, out: Vec::new() };
//! Signup::visit_all(&mut labels);
//! assert_eq!(labels.out, ["Name", "Password"]);
//!
//! let report = value.report(&*i18n.format());
//! assert_eq!(report.first_invalid(), Some(&Signup::KEYS.name.into()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate self as egui_mineral_model;

pub mod form;
pub mod i18n;
pub mod range;
#[doc(hidden)]
pub mod sanitize;
pub mod select;
pub mod semantic;

pub use jiff;

/// Implements `Debug` printing the type name only, for types holding closures, trait objects or borrows.
/// Takes the type name with optional lifetime or type arguments: `opaque_debug!(Form<'_, T>)`, `opaque_debug!(Runtime<K>)`.
#[doc(hidden)]
#[macro_export]
macro_rules! opaque_debug {
    ($name:ident <$($lt:lifetime),+, $($ty:ident),+>) => {
        impl<$($ty),+> ::core::fmt::Debug for $name<$($lt),+, $($ty),+> {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
    ($name:ident <$($ty:ident),+>) => {
        impl<$($ty),+> ::core::fmt::Debug for $name<$($ty),+> {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
    ($name:ident $(<$($lt:lifetime),+>)?) => {
        impl ::core::fmt::Debug for $name $(<$($lt),+>)? {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
}

#[cfg(test)]
mod test_support {
    use crate::i18n::LocaleFormat;

    #[cfg(feature = "icu")]
    pub(crate) fn en_us() -> impl LocaleFormat + 'static {
        crate::i18n::IcuFormat::new(&crate::i18n::locale!("en-US")).unwrap()
    }

    #[cfg(not(feature = "icu"))]
    pub(crate) fn en_us() -> impl LocaleFormat + 'static {
        crate::i18n::AsciiFormat::new(&crate::i18n::locale!("en-US"))
    }
}
