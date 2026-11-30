# egui_mineral_macros

[docs.rs](https://docs.rs/egui_mineral_macros) | [crates.io](https://crates.io/crates/egui_mineral_macros) | [repository](https://github.com/lajosbencz/egui_mineral)

<!-- cargo-rdme start -->

Macros for [egui_mineral](https://crates.io/crates/egui_mineral). Do not depend on this crate:
`egui_mineral` re-exports it.

`#[derive(Route)]` implements `egui_mineral::nav::Route` for an enum whose variants carry
`#[route("/user/{id}")]` patterns (`{param?}` for a trailing optional parameter). Use it through
`egui_mineral::nav::Route`, which names both the trait and this derive. The derives find `egui_mineral` from the
calling crate's manifest: its own dependency, else the re-export of the stylekit it depends on
(`egui_mineral_material::egui_mineral`); `#[route(crate = path)]` and `#[key_salt(crate = path)]` name it
explicitly.

`#[derive(KeySalt)]` implements `egui_mineral::semantic::KeySalt`: a unit variant or unit struct is keyed by its
kebab-case name (`ListItem` -> `list-item`), fields append their own keys joined by `-`, a struct with fields is
keyed by its fields alone. `#[key_salt(rename = "key")]` on a variant or the type fixes the name,
`#[key_salt(crate = path)]` on the type overrides the found `egui_mineral`.

`#[derive(Form)]` declares a form on a struct with named fields: per field a typed key in `T::KEYS`
(`T::KEYS.start_date`, keyed `start-date`), its presentation and rules, plus `FormModel`, `FormKeys` and
`VisitFields` impls. Use it through `egui_mineral_model::form::Form` (or `egui_mineral::form::Form`), which
documents the `#[form(..)]` attributes.

`view!` writes form layouts as `fn`s expanded to `FormUi` calls at compile time. Use it through a stylekit's
`view!` (`egui_mineral_material::view!`), which binds the kit; `egui_mineral::form` documents the grammar.

`messages!(mod msg = "locales/en-US.ftl")` turns the Fluent catalog at that path (relative to the crate root)
into a module of typed message ids. Use it through `egui_mineral::i18n::messages`, which documents it.

<!-- cargo-rdme end -->

License: [GPL-3.0-or-later](https://github.com/lajosbencz/egui_mineral/blob/master/LICENSE)
