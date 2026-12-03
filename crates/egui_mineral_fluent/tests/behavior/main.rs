//! Interaction contracts of the components: input, focus, response fields, agent keys and catalogs.

#[path = "../support/mod.rs"]
#[expect(dead_code, reason = "shared by the test binaries, each uses a part")]
mod support;

mod actions;
mod alignment;
mod collections;
mod extras;
mod feedback;
mod i18n;
mod icons;
mod inputs;
mod keys;
mod menu;
mod navigation;
mod number_field;
mod pan;
mod semantics;
mod surfaces;
mod text_field;
#[cfg(feature = "view")]
mod view;
