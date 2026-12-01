# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]
## [0.22.1](https://github.com/lajosbencz/egui_mineral/compare/egui_mineral_model-v0.22.0...egui_mineral_model-v0.22.1) - 2026-12-01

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
