//! [Material Design 3](https://m3.material.io) stylekit for [egui_mineral](https://crates.io/crates/egui_mineral)
//! and [egui](https://github.com/emilk/egui): color, typography and motion tokens, a theme engine and components
//! built on the core behavior models. See every component in the
//! [live showcase](https://lajosbencz.github.io/egui_mineral/material/).
//!
//! Components by MD3 category: [`actions`], [`communication`], [`containment`], [`navigation`], [`selection`],
//! [`text_inputs`], plus [`extras`] (feature `extras`).
//!
//! Targets egui 0.37 on native and wasm. Pre-1.0: any minor release may break the API.
//!
//! # Use
//!
//! ```sh
//! cargo add egui_mineral_material
//! cargo add eframe@0.37
//! ```
//!
//! Pass a [`Material`] to [`Runtime::new`](egui_mineral::runtime::Runtime::new) once, import the [`prelude`] and
//! show widgets in each pass:
//!
//! ```
//! use std::sync::Arc;
//!
//! use egui_mineral_material::{egui, prelude::*};
//!
//! struct App {
//!     rt: Arc<Rt>,
//!     clicks: u32,
//! }
//!
//! impl App {
//!     fn new(ctx: &egui::Context) -> Result<Self, InitError> {
//!         let rt = Runtime::new(ctx, Material::default())?;
//!         Ok(Self { rt, clicks: 0 })
//!     }
//!
//!     /// Call from `eframe::App::ui`.
//!     fn ui(&mut self, ui: &mut egui::Ui) {
//!         // Disjoint field borrows; the `Arc` is not cloned per frame.
//!         let rt = &self.rt;
//!         let clicks = &mut self.clicks;
//!         rt.pass(ui, |ui| {
//!             if ui.mineral(PushButton::new("counter", format!("Clicked {clicks} times"))).clicked() {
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
//! Each native window can run its own runtime, with its own theme, tokens, locale and density.
//!
//! # Entry points
//!
//! - Anything that yields a [`WidgetResponse`](egui_mineral::widget::WidgetResponse) is a
//!   [`MineralWidget`](egui_mineral::widget::MineralWidget) (leaf or [`Composite`](egui_mineral::widget::Composite))
//!   and is shown with `ui.mineral(..)` on a [`MineralUi`](egui_mineral::widget::MineralUi).
//! - Containers, groups and overlays have `show(..)` returning their own `*Response`: in-layout ones take
//!   `&mut MineralUi`, floating and modal ones take the [`Runtime`](egui_mineral::runtime::Runtime), anchored
//!   popups take the anchor `&Response`. Open state is passed at show time (`show(.., open: &mut bool, ..)`,
//!   `show_modal(.., open, ..)`).
//!
//! # Cargo features
//!
//! | Feature | Default | Adds |
//! |---|---|---|
//! | `extras` | yes | The [`extras`] module (components without an MD3 counterpart), [`prelude`] re-exports of them and `ValueSlider::value_field` |
//! | `icu` | yes | ICU4X locale formatting (`egui_mineral/icu`); without it [`AsciiFormat`](egui_mineral::i18n::AsciiFormat) |
//! | `persist-json` | | JSON persistence codec (`egui_mineral/persist-json`) |
//! | `persist-toml` | yes | TOML persistence codec (`egui_mineral/persist-toml`) |
//! | `persist-fs` | yes | Native file-backed storage (`egui_mineral/persist-fs`) |
//! | `platform-pickers`, `platform-clipboard`, `platform-notify` | | File dialogs, OS clipboard, OS notifications (`egui_mineral/platform-*`) |
//! | `platform-native` | | All three `platform-*` features |
//! | `web-save-stream` | | Chromium streams `save_file_writer` to disk (`egui_mineral/web-save-stream`); implies `platform-pickers` |
//! | `spawn-tokio` | | Native only: `TokioSpawner` over the app's Tokio runtime handle (`egui_mineral/spawn-tokio`) |
//! | `spawn-wasm` | | wasm32 only: `WasmSpawner` over `spawn_local` (`egui_mineral/spawn-wasm`) |
//! | `bundled-icons` | yes | Material Symbols Rounded fonts, filled and outlined ([3 MB](https://github.com/lajosbencz/egui_mineral#release-size)); without it `Material::new` and `Default` are absent: use [`Material::from_icon_fonts`] |
//! | `theme-file` | | TOML theme files and live reload ([`theme::load_toml`], [`theme::watch`]); native only |
//! | `unstable-catalog` | | [`catalog`]: each component's category and spec origin ([`catalog::CATALOG`]) |
//! | `unstable-spec` | | Public [`spec::tokens`] and [`spec::defaults`]: the generated Compose Material3 values, changed by every re-pin of the Compose sources |
//!
//! `unstable-*` features are outside the semver guarantee: any release may change them.
//!
//! Features only add: a minimal build turns the defaults off and lists what it needs, e.g. for wasm32
//! without ICU4X and with an app-supplied icon font:
//!
//! ```sh
//! cargo add egui_mineral_material --no-default-features --features platform-clipboard,spawn-wasm
//! ```
// Feature-gated items: docs.rs (all features) links when the feature is off.
#![cfg_attr(
    not(feature = "extras"),
    doc = "",
    doc = "[`extras`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/extras/index.html"
)]
#![cfg_attr(
    not(feature = "unstable-catalog"),
    doc = "",
    doc = "[`catalog`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/catalog/index.html",
    doc = "[`catalog::CATALOG`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/catalog/constant.CATALOG.html"
)]
#![cfg_attr(
    not(feature = "unstable-spec"),
    doc = "",
    doc = "[`spec::tokens`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/spec/tokens/index.html",
    doc = "[`spec::defaults`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/spec/defaults/index.html"
)]
#![cfg_attr(
    not(all(feature = "theme-file", not(target_arch = "wasm32"))),
    doc = "",
    doc = "[`theme::load_toml`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/theme/fn.load_toml.html",
    doc = "[`theme::watch`]: https://docs.rs/egui_mineral_material/latest/egui_mineral_material/theme/fn.watch.html"
)]
#![cfg_attr(docsrs, feature(doc_cfg))]
// docs/rules.md rule 10; tests may panic.
#![cfg_attr(
    not(test),
    deny(clippy::panic, clippy::unwrap_used, clippy::expect_used, clippy::unreachable)
)]

pub mod actions;
/// Window size classes, density and minimum interactive size.
pub mod adaptive;
/// Component provenance: category and spec origin.
///
/// **Unstable:** outside the semver guarantee; any release may change it.
#[cfg(feature = "unstable-catalog")]
pub mod catalog;
/// MD3 color schemes from a seed (material-color-utilities). Brand colors: key colors on
/// [`SchemeSpec`](color::SchemeSpec) give a role group its palette, and
/// [`Material::set_overrides`] pins exact roles across [`Material::apply`] and [`Material::set_contrast`].
///
/// ```
/// use egui::{Color32, Theme};
/// use egui_mineral_material::{Material, color::{ColorOverrides, SchemeSpec}};
///
/// const BRAND: Color32 = Color32::from_rgb(0xE6, 0x00, 0x7E);
/// let (ctx, material) = (egui::Context::default(), Material::default());
/// material.apply(&ctx, SchemeSpec::new(BRAND).tertiary(Color32::from_rgb(0x00, 0x7A, 0x33)));
/// material.set_overrides(&ctx, Theme::Light, ColorOverrides { primary: Some(BRAND), ..Default::default() });
/// assert_eq!(material.tokens(Theme::Light).color.primary, BRAND);
/// ```
pub mod color;
pub mod communication;
pub mod containment;
#[cfg(feature = "extras")]
pub mod extras;
/// Font and icon installation.
pub mod fonts;
mod icon_set;
/// Material Symbols constants, generated by `tools/material_symbols`.
pub mod icons;
mod material;
mod material_icon;
mod motion;
pub mod navigation;
pub mod prelude;
pub mod scroll;
pub mod selection;
pub mod spec;
#[cfg(all(test, feature = "bundled-icons"))]
mod test_support;
pub mod text_inputs;
/// Theme engine: seeded or custom tokens per brightness and contrast; TOML files with feature `theme-file`.
pub mod theme;
mod tokens;
/// MD3 type scale.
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
/// use egui_mineral_material::prelude::*;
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
/// egui_mineral_material::view! {
///     component MemberRow(m: Member) {
///         Row { m.name { stretch } }
///     }
///
///     pub component TeamForm(t: Team) -> Act {
///         Row { t.title { stretch, prefix: "#" }, t.public },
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
/// fn team(ui: &mut MaterialUi<'_>, state: &mut FormState, team: &mut Team) {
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
/// use egui_mineral_material::prelude::*;
///
/// #[derive(Default, egui_mineral::form::Form)]
/// struct Login {
///     user: String,
/// }
///
/// egui_mineral_material::view! {
///     component Twice(l: Login) {
///         l.user,
///         l.user,
///     }
/// }
/// ```
#[macro_export]
macro_rules! view {
    ($($t:tt)*) => {
        $crate::egui_mineral::__view! { kit = $crate::Material; core = $crate::egui_mineral; $($t)* }
    };
}

pub use egui_mineral;
pub use egui_mineral::egui;
pub use egui_mineral::icon::Icon;
pub use icon_set::IconSet;
pub use material::{Material, MaterialExt, MaterialUi, MaterialUiExt, Rt};
pub use material_icon::MaterialIcon;
pub use widget::{
    leading::{Leading, LeadingPaint},
    vocab::{IconAction, Size, TextAction},
};

pub(crate) use egui_mineral::kit::{tr, tr_or};
