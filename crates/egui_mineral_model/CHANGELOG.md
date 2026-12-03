# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.24.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.23.0...egui_mineral_model-v0.24.0) - 2026-12-03

Changed: `form`. Everything else is unchanged.

### Added

- *(form)* [**breaking**] form contexts are typed, nested values take the context their parent's provides
  Adds Provide<C> (every context provides (), #[derive(FormContext)] provides itself, app impls project parts), key context() accessors and FormModel for ().
  - Migration: Validation::context returns &T::Context, not Option; drop the unwrap.
  - Migration: a nested or list value's context must be provided by its parent's; derive FormContext on shared context types or impl Provide for projections.
  - Migration: spec_in_context and show_if_in_context take fn(&T, &T::Context); FieldKey, NestedKey, ListKey, VariantKey, the Visit* traits and FormUi require T: FormModel.
  - Migration: nested_context is removed; use key.context(ctx).
- *(form)* [**breaking**] Option<T> means may-be-empty with T's widget, choices select Pick or OptionalPick
  Adds kind::OptionalPick, OptionalKind, #[derive(Pick)], required Pick fields for any T: Clone + PartialEq and Option<String> text fields in both kits.
  - Migration: Option<T> is no longer a pick by itself; add `choices = ..` to the field or `#[derive(Pick)]` to T.
  - Migration: kit FieldWidget impls for picks over Option<K> move from kind::Pick to kind::OptionalPick; kind::Pick binds K.
- *(form)* [**breaking**] edits come back typed as the derived <T>Edit, with ListEdit for lists and Action fields as buttons
  Adds FormModel::Edit and decode, ListEdit, decode_field/nested/list/variant, form::Action with kind::Action and both kits' button widgets, Interaction::activate, FormEdit::Activated and Replaced, FormResponse::paths and edited_at, FieldPath::from_key, DynEdit.
  - Migration: FormResponse<R> is FormResponse<T, R> and edits holds T::Edit; match the derived <T>Edit, or read FormResponse::paths for path edits.
  - Migration: FormModel requires type Edit and fn decode; hand-written models use `type Edit = FormEdit` and return `Some(edit.clone())`.
  - Migration: FormResponse::edited takes a key of T; use edited_at(&path) for other paths.
  - Migration: #[derive(Form)] adds a <Type>Edit enum next to the type; rename a type of that name.
- *(form)* [**breaking**] field widgets edit through FieldCtx::edit and return an Interaction; the form detects changes itself and reports edit gestures
  Adds Interaction (typing, commit, drag, blur, submit, pending), FieldInput::same_value, EditGesture, FormResponse::gesture and FormState::track_gesture.
  - Migration: FieldCtx::value is read-only and with_value, changed, committed, blurred, submit and pending are gone; edit through `f.edit(blank, |v| (response, Interaction::typing().blur(lost)))`.
  - Migration: FieldInput requires Clone + PartialEq; derive them on custom field value types.
  - Migration: writing the value a field already holds is no edit; FormResponse::edits and dirty state skip it.
- *(form)* [**breaking**] FormUi takes two lifetimes, tables head single columns and draw nothing without rows, numeric kinds need no where clause
  Adds Table::heading(column, label) and MineralUi::reborrow; kind::Number and kind::Slider are FieldKind for every Numeric.
  - Migration: FormUi<'_, '_, '_, K, T> is FormUi<'_, '_, K, T>; drop one `'_`.
  - Migration: a Table without rows draws no headings; show headings for an empty list outside the table.
  - Migration: Table::headings sets the column count only while Table::columns is unset; call columns(n) after it to override.

### Other

- *(form)* shared pick labels and commit interaction in core instead of per-kit helpers
  New API: Choices::localized, Interaction::committed.
## [0.23.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.22.0...egui_mineral_model-v0.23.0) - 2026-12-01

### Other

- updated the following local packages: egui_mineral_macros
## [0.22.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.21.0...egui_mineral_model-v0.22.0) - 2026-12-01

### Other

- updated the following local packages: egui_mineral_macros
## [0.21.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.20.0...egui_mineral_model-v0.21.0) - 2026-12-01

### Added

- *(form)* #[form(message, supporting_message)] and FieldSpec::with_options
  message attributes are Label::Message shorthands; with_options sets an app kind's own options.
- *(i18n)* core and model messages fall back to their English source text; messages! complete flag
  Adds I18n::add_fallback and a CATALOG for exported message schemas; a catalog lacking an inherited message builds unless `complete` and shows the source text with a one-time warning.

## [0.20.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.19.0...egui_mineral_model-v0.20.0) - 2026-12-01

### Added

- *(form)* [**breaking**] view! tree grammar with typed actions, events, labelled rows, tables, set and layouts over no value

## [0.19.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.18.0...egui_mineral_model-v0.19.0) - 2026-11-30

### Other

- updated the following local packages: egui_mineral_macros

## [0.18.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.17.0...egui_mineral_model-v0.18.0) - 2026-11-29

### Added

- *(form)* [**breaking**] FormUi::enabled and view! Enabled, form context in spec expressions, section headings wait for the first field shown

## [0.17.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.16.0...egui_mineral_model-v0.17.0) - 2026-11-29

### Added

- *(form)* [**breaking**] typed form context, section attr, field widget ids, enum forms with view! match and Filtered, number increment and scrub

## [0.16.0](https://github.com/lajosbencz/egui_mineral/releases/tag/egui_mineral_model-v0.16.0) - 2026-11-29

### Added

- *(model)* [**breaking**] toolkit-free egui_mineral_model crate, derive label id patterns

### Other

- *(form)* [**breaking**] FieldId and FormPass driver API, field_named checks, uniform key constructors
