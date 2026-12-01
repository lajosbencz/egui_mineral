# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
## [0.23.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.22.0...egui_mineral_macros-v0.23.0) - 2026-12-01

Changed: `form`. Everything else is unchanged.

### Added

- *(form)* [**breaking**] tables head columns with their first row's field labels and end rows per list item; view! list rows assign to a place
  Adds Table::headings and columns, Placement::end_row and FormUi::end_row; FormUi::list ends a row per item. view! `for .. in p.list [..] => *place` assigns the row rects.
  - Migration: Table::new takes only the id salt; pass headings with `.headings([..])` or let the first row's field labels head the columns.
  - Migration: a Table without `headings` or `columns` ends rows only at FormUi::end_row or a list item; use `.columns(n)` for a fixed count.
  - Migration: view! `Table(headings..)` is `Table { headings: [..] }`, or `Table` with headings from the cells.
## [0.22.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.21.0...egui_mineral_macros-v0.22.0) - 2026-12-01

Changed: `form`. Everything else is unchanged.

### Added

- *(form)* [**breaking**] LabelGrid for any kit; list controls as table cells with kit glyphs, tooltips and core labels; view! method props and list rows
  Adds form::LabelGrid and LabelRows (Material FormGrid builds on them), FormKit::text_size, ListControls::cells and tooltip, ListAction::label, core list messages, KeyName in the prelude, view! `.method(a, b)` props and `for .. in p.list [..] => rows`. List row rects now cover the fields placed in them, also inside filtered.
  - Migration: FormKitControls declares `type Glyph` (Material and Fluent: `Icon`) and list_control takes `ListControl<'_, Self::Glyph>`; ListControls is generic over the glyph, inferred from list_with.
  - Migration: ListControl::label is `&str`, defaulting to the core messages (ListAction::label), and ListControl gains `tooltip`; kits drop their own list labels and attach the tooltip.
  - Migration: mineral-list-add, -remove, -move-up and -move-down are core messages; catalogs with `complete` define mineral-list-add.
  - Migration: Material FormGrid gaps are exact (8dp rows, 24dp before and 12dp after sections) instead of adding egui's item spacing.
## [0.21.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.20.0...egui_mineral_macros-v0.21.0) - 2026-12-01

### Added

- *(form)* #[form(message, supporting_message)] and FieldSpec::with_options
  message attributes are Label::Message shorthands; with_options sets an app kind's own options.
- *(i18n)* core and model messages fall back to their English source text; messages! complete flag
  Adds I18n::add_fallback and a CATALOG for exported message schemas; a catalog lacking an inherited message builds unless `complete` and shows the source text with a one-time warning.

## [0.20.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.19.0...egui_mineral_macros-v0.20.0) - 2026-12-01

### Added

- *(form)* [**breaking**] view! tree grammar with typed actions, events, labelled rows, tables, set and layouts over no value

## [0.19.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.18.0...egui_mineral_macros-v0.19.0) - 2026-11-30

### Added

- *(form)* [**breaking**] view! is a thin template over plain FormUi layout fns; FormKit splits off FormKitControls

## [0.18.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.17.0...egui_mineral_macros-v0.18.0) - 2026-11-29

### Added

- *(form)* [**breaking**] FormUi::enabled and view! Enabled, form context in spec expressions, section headings wait for the first field shown

## [0.17.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.16.0...egui_mineral_macros-v0.17.0) - 2026-11-29

### Added

- *(form)* [**breaking**] typed form context, section attr, field widget ids, enum forms with view! match and Filtered, number increment and scrub

## [0.16.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.15.0...egui_mineral_macros-v0.16.0) - 2026-11-29

### Added

- *(model)* [**breaking**] toolkit-free egui_mineral_model crate, derive label id patterns
- *(form)* [**breaking**] port showcases to view!, shared FormUi::value, duplicate placement error
- *(form)* [**breaking**] view! compile-time form layout macro per kit
- *(form)* [**breaking**] form containers, field props, KEYS, keyed lists, placeable submit
- *(form)* [**breaking**] live-edit forms: number options, commit_on_submit/disabled, show_if/enabled_if/section derive, edits, mixed values, filtered fields

### Fixed

- *(form)* view! add_with requires an add label

### Other

- *(form)* [**breaking**] FieldId and FormPass driver API, field_named checks, uniform key constructors

## [0.15.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.14.0...egui_mineral_macros-v0.15.0) - 2026-11-28

### Other

- align published crates on one breaking version

## [0.14.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.13.0...egui_mineral_macros-v0.14.0) - 2026-11-28

### Added

- *(form)* [**breaking**] DynForm for forms described at runtime; FormFields::field_count replaces the FIELDS const.

## [0.13.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.12.0...egui_mineral_macros-v0.13.0) - 2026-11-27

### Added

- *(form)* [**breaking**] declaration-first forms via #[derive(Form)] with typed field keys, model-owned rules, widget kinds dispatched to kit FieldWidget impls and Fluent attribute labels; Material, Fluent and showcase ported.

## [0.8.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.7.0...egui_mineral_macros-v0.8.0) - 2026-11-21

### Other

- drop comments that restate code and the stale speedup figure; keep invariants, quirks and spec pointers.
- *(core)* [**breaking**] typed i18n::Locale replaces locale strings in I18n, Localizer, LocaleFormat and both formats; locale! checks tags at compile time and messages! emits msg::CATALOG tagged by its file name.
- [**breaking**] value-keyed ids and agent keys for every value collection with one ItemKey bound, typed Combobox/Carousel/TransferList bindings, kit modules renamed off core names, and typed Form values (FieldValue, FormValues, checkbox/select/date kinds).
- [**breaking**] bindings are new/optional/multi with item(value, x) builders, accordions, lists and tables key state by app keys (table::Rows<K>), and Material Combobox/Search report values; adds #[derive(KeySalt)], Fluent FormExt, own dnd/child responses and constructors for non_exhaustive ComboList, PullInput, Surroundings and OverflowItem.

## [0.7.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.6.0...egui_mineral_macros-v0.7.0) - 2026-11-20

### Other

- Merge remote-tracking branch 'origin/master'
- *(core)* [**breaking**] nav::__private::segment drops its unused field parameter.
- *(i18n)* [**breaking**] typed message ids generated from the source catalog by i18n::messages!; I18n::tr, kit::tr and ValidationError::localized take them instead of string ids. Stylekit catalogs inherit the core message schema at compile time and unused catalog messages fail dead_code.

## [0.6.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.5.0...egui_mineral_macros-v0.6.0) - 2026-11-19

### Added

- *(core)* [**breaking**] persist-fs no longer implies the codecs, defaults ship persist-toml only, so serde_json is opt-in via persist-json.

## [0.5.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.4.0...egui_mineral_macros-v0.5.0) - 2026-11-19

### Other

- bump published crates to 0.5.0 for the dismissal behavior change.

## [0.4.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.3.0...egui_mineral_macros-v0.4.0) - 2026-11-19

### Other

- bump the published crates to 0.4.0 for the breaking theme change.

## [0.3.0](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_macros-v0.2.0...egui_mineral_macros-v0.3.0) - 2026-11-19

### Other

- bump published crates to 0.3.0 for the breaking release.
- per-crate versions and changelogs, caret workspace requirements, per-crate tags.
