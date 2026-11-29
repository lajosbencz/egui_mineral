//! [Fluent 2](https://fluent2.microsoft.design) stylekit for [egui_mineral](https://crates.io/crates/egui_mineral)
//! and [egui](https://github.com/emilk/egui), ported from Fluent UI React v9: alias color tokens per theme and
//! brand, the type ramp, geometry, shadows and motion, a theme engine and components built on the core behavior
//! models. See every component in the [live showcase](https://lajosbencz.github.io/egui_mineral/fluent/).
//!
//! Components by category: [`actions`], [`inputs`], [`feedback`], [`surfaces`], [`navigation`], [`data`], plus
//! [`extras`] (feature `extras`).
//!
//! Targets egui 0.37 on native and wasm. Pre-1.0: any minor release may break the API.
//!
//! # Use
//!
//! ```sh
//! cargo add egui_mineral_fluent
//! cargo add eframe@0.37
//! ```
//!
//! Pass a [`Fluent`] to [`Runtime::new`](egui_mineral::runtime::Runtime::new) once, import the [`prelude`] and
//! show widgets in each pass:
//!
//! ```
//! use std::sync::Arc;
//!
//! use egui_mineral_fluent::{egui, prelude::*};
//!
//! struct App {
//!     rt: Arc<Rt>,
//!     clicks: u32,
//! }
//!
//! impl App {
//!     fn new(ctx: &egui::Context) -> Result<Self, InitError> {
//!         let rt = Runtime::new(ctx, Fluent::default())?;
//!         Ok(Self { rt, clicks: 0 })
//!     }
//!
//!     /// Call from `eframe::App::ui`.
//!     fn ui(&mut self, ui: &mut egui::Ui) {
//!         // Disjoint field borrows; the `Arc` is not cloned per frame.
//!         let rt = &self.rt;
//!         let clicks = &mut self.clicks;
//!         rt.pass(ui, |ui| {
//!             let label = format!("Clicked {clicks} times");
//!             if ui.mineral(PushButton::new("counter", label).appearance(ButtonAppearance::Primary)).clicked() {
//!                 *clicks += 1;
//!             }
//!         });
//!     }
//! }
//! # let ctx = egui::Context::default();
//! # let mut app = App::new(&ctx)?;
//! # let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.ui(ui));
//! # output.textures_delta.clear();
//! # Ok::<(), InitError>(())
//! ```
//!
//! Each native window can run its own runtime, with its own theme, brand and locale.
//!
//! # Entry points
//!
//! - Anything that yields a [`WidgetResponse`](egui_mineral::widget::WidgetResponse) is a
//!   [`MineralWidget`](egui_mineral::widget::MineralWidget) and is shown with `ui.mineral(..)` on a
//!   [`MineralUi`](egui_mineral::widget::MineralUi).
//! - Groups have `show(..)` returning their own `*Response` ([`actions::SplitButton`]).
//!
//! # Cargo features
//!
//! | Feature | Default | Adds |
//! |---|---|---|
//! | `icu` | yes | ICU4X locale formatting (`egui_mineral/icu`); without it [`AsciiFormat`](egui_mineral::i18n::AsciiFormat) |
//! | `persist-json` | | JSON persistence codec (`egui_mineral/persist-json`) |
//! | `persist-toml` | yes | TOML persistence codec (`egui_mineral/persist-toml`) |
//! | `persist-fs` | yes | Native file-backed storage (`egui_mineral/persist-fs`) |
//! | `platform-pickers`, `platform-clipboard`, `platform-notify` | | File dialogs, OS clipboard, OS notifications (`egui_mineral/platform-*`) |
//! | `platform-native` | | All three `platform-*` features |
//! | `web-save-stream` | | Chromium streams `save_file_writer` to disk (`egui_mineral/web-save-stream`); implies `platform-pickers` |
//! | `spawn-tokio` | | Native only: `TokioSpawner` over the app's Tokio runtime handle (`egui_mineral/spawn-tokio`) |
//! | `spawn-wasm` | | wasm32 only: `WasmSpawner` over `spawn_local` (`egui_mineral/spawn-wasm`) |
//! | `bundled-icons` | yes | Fluent UI System Icons resizable font (1.6 MB); without it use [`Fluent::from_icon_fonts`] |
//! | `extras` | yes | The [`extras`] module (components beyond Fluent UI React v9) and its [`prelude`] re-exports |
//! | `unstable-catalog` | | [`catalog`]: each component's category and React v9 styles file ([`catalog::CATALOG`]) |
//! | `unstable-spec` | | Public [`spec::tokens`] and [`spec::defaults`]: the generated Fluent UI React v9 values, changed by every re-pin of the sources |
//!
//! `unstable-*` features are outside the semver guarantee: any release may change them.
//!
//! Features only add: a minimal build turns the defaults off and lists what it needs, e.g. for wasm32
//! without ICU4X and with an app-supplied icon font:
//!
//! ```sh
//! cargo add egui_mineral_fluent --no-default-features --features platform-clipboard,spawn-wasm
//! ```
// Feature-gated items: docs.rs (all features) links when the feature is off.
#![cfg_attr(
    not(feature = "unstable-catalog"),
    doc = "",
    doc = "[`catalog`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/catalog/index.html",
    doc = "[`catalog::CATALOG`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/catalog/constant.CATALOG.html"
)]
#![cfg_attr(
    not(feature = "unstable-spec"),
    doc = "",
    doc = "[`spec::tokens`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/spec/tokens/index.html",
    doc = "[`spec::defaults`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/spec/defaults/index.html"
)]
#![cfg_attr(
    not(feature = "extras"),
    doc = "",
    doc = "[`extras`]: https://docs.rs/egui_mineral_fluent/latest/egui_mineral_fluent/extras/index.html"
)]
#![cfg_attr(docsrs, feature(doc_cfg))]
// docs/rules.md rule 10; tests may panic.
#![cfg_attr(
    not(test),
    deny(clippy::panic, clippy::unwrap_used, clippy::expect_used, clippy::unreachable)
)]

pub mod actions;
/// Component provenance: category and React v9 styles file.
///
/// **Unstable:** outside the semver guarantee; any release may change it.
#[cfg(feature = "unstable-catalog")]
pub mod catalog;
pub mod data;
#[cfg(feature = "extras")]
pub mod extras;
pub mod feedback;
mod fluent;
/// Font and icon installation.
pub mod fonts;
mod icon;
mod icon_set;
pub mod icons;
pub mod inputs;
pub mod navigation;
mod policy;
pub mod prelude;
pub mod scroll;
pub mod spec;
pub mod surfaces;
/// Theme engine: web light, web dark and high contrast tokens against a brand ramp.
pub mod theme;
mod tokens;
/// Fluent type ramp.
pub mod typography;
mod widget;

pub(crate) type Msg = egui_mineral::i18n::Message<'static>;

egui_mineral::i18n::messages!(
    #[cfg_attr(
        not(all(feature = "extras", feature = "unstable-catalog")),
        expect(dead_code, reason = "messages of the disabled features")
    )]
    pub(crate) mod msg = "locales/en-US.ftl",
    prefix = "mineral-",
    inherit = [egui_mineral::core_messages, egui_mineral::model_messages]
);

/// Compile-time form layout: `component`s that place a `#[derive(Form)]` value's fields with this kit, expanded
/// to plain [`FormUi`](egui_mineral::form::FormUi) calls.
///
/// ```
/// use egui_mineral::form::{Form, FormState};
/// use egui_mineral_fluent::prelude::*;
///
/// #[derive(Default, Form)]
/// struct Member {
///     #[form(label = "Name", required)]
///     name: String,
/// }
///
/// #[derive(Default, Form)]
/// struct Team {
///     #[form(label = "Team")]
///     title: String,
///     #[form(label = "Public")]
///     public: bool,
///     #[form(list)]
///     members: Vec<Member>,
/// }
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// enum Act {
///     Cancel,
/// }
///
/// egui_mineral_fluent::view! {
///     component MemberRow(m: Member) {
///         Row { m.name { stretch } }
///     }
///
///     pub component TeamForm(t: Team) -> Act {
///         Row { t.title { stretch, icon_before: egui_mineral_fluent::icons::ICON_PEOPLE }, t.public },
///         if !t.title.is_empty() {
///             Section("Crew"),
///         }
///         for m in t.members [divider, remove, reorder, add: "Add member"] {
///             MemberRow(m)
///         }
///         Row {
///             FormError { stretch },
///             PushButton("Cancel") { on: Act::Cancel },
///             Submit,
///         }
///     }
/// }
///
/// fn team(ui: &mut FluentUi<'_>, state: &mut FormState, team: &mut Team) {
///     let r = TeamForm::show(ui, Form::new("team", state, team));
///     if r.submitted || r.inner == Some(Act::Cancel) {
///         // close
///     }
/// }
/// ```
///
/// - `component Name(bind: T, extra: Ty..) -> Act { .. }`: a unit type with `show(ui, Form<T>, extra..)` returning
///   [`FormResponse`](egui_mineral::form::FormResponse)`<Option<Act>>`, and `place(f, act, extra..)` for nesting.
///   `bind` names the value: `&T` in expressions, `bind.field` the field's key.
/// - Items are comma separated, the comma optional after `}`; props (`name: expr`) and flags (`name`) first.
/// - `bind.field { props }`: the field with its [`FieldWidget::Props`](egui_mineral::form::FieldWidget::Props)
///   setters, a flag sets `true`.
/// - Layout props on any child: `stretch` (or `stretch: weight`), `width: points`, `align: top|center|bottom|start|end`.
/// - `Row`, `Column` (props `gap`), `Spacer`, `Section(title)`, `Divider`, `Submit`, `FormError`;
///   `Filtered(keep) { .. }` shows the children whose label `keep` (`FnMut(&str) -> bool`) accepts
///   ([`FormUi::filtered`](egui_mineral::form::FormUi::filtered)); `Enabled(cond) { .. }` greys out the children
///   while `cond` is `false` ([`FormUi::enabled`](egui_mineral::form::FormUi::enabled)).
/// - `Name(args..) { props, children }`: `Name::new(salt, args..)` with props as builder calls, a
///   [`Container`](egui_mineral::form::Container) with children, else a widget; `on: act` sets the action on a
///   click. `key: salt` replaces the default salt `<component>-<n>`.
/// - `Name(bind)`, `Name(bind.field, args..)`: another component on the value or a nested field.
/// - `match bind.field { Enum::Variant(x) => { .. }, Enum::Unit => { .. }, _ => {} }` on a `nested` enum form
///   field: a `Variant(x)` arm places fields of the variant's value as `x.field`, other arms place content on
///   `bind`; arms take no guards.
/// - `if cond { .. } else { .. }`, `for item in bind.list [divider, remove, reorder, add: label, add_with: expr] { .. }`;
///   `add_with` builds the added item (default `Default::default()`) and needs `add`.
/// - `Custom { |ui, value| response }`: app content; edits through `value` are code edits.
/// - A field is placed at most once per component, once per branch of an `if`:
///
/// ```compile_fail
/// use egui_mineral_fluent::prelude::*;
///
/// #[derive(Default, egui_mineral::form::Form)]
/// struct Login {
///     user: String,
/// }
///
/// egui_mineral_fluent::view! {
///     component Twice(l: Login) {
///         l.user,
///         l.user,
///     }
/// }
/// ```
#[macro_export]
macro_rules! view {
    ($($t:tt)*) => {
        $crate::egui_mineral::__view! { kit = $crate::Fluent; core = $crate::egui_mineral; $($t)* }
    };
}

pub use egui_mineral;
pub use egui_mineral::egui;
pub use egui_mineral::icon::Icon;
pub use fluent::{Fluent, FluentExt, FluentUi, Rt};
pub use icon::FluentIcon;
pub use icon_set::IconSet;
pub use widget::vocab::{IconPosition, Size};

pub(crate) use egui_mineral::kit::{tr, tr_or};
