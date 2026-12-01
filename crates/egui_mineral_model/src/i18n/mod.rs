//! Fluent messages and locale formatting, owned by [`I18n`]: `IcuFormat` (ICU4X, feature `icu`), else
//! [`AsciiFormat`]. Message ids are items [`messages!`] generates from the source catalog.
//!
//! ```
//! use egui_mineral_model::i18n::{AsciiFormat, DateFields, DateLength, I18n, LocaleFormat};
//!
//! // hello = Hello
//! // greet = Hello { $name }
//! egui_mineral_model::i18n::messages!(mod msg = "tests/locales/en-US.ftl");
//!
//! let catalogs = [msg::CATALOG];
//! let i18n = I18n::with_format(egui_mineral_model::i18n::locale!("und"), AsciiFormat::default(), &catalogs)?;
//! assert_eq!(i18n.tr(msg::HELLO), "Hello");
//! assert_eq!(i18n.tr(msg::Greet { name: "Ann".into() }), "Hello Ann");
//!
//! let date = egui_mineral_model::jiff::civil::date(2026, 11, 17);
//! assert_eq!(i18n.format().date(date, DateFields::YearMonthDay, DateLength::Numeric), "2026-11-17");
//! # Ok::<(), egui_mineral_model::i18n::I18nError>(())
//! ```
//!
//! ICU4X bakes data for every CLDR locale. An app ships a subset by pointing `ICU4X_DATA_DIR` at data
//! generated with the `icu4x-datagen` matching its `icu_*` version (all markers; the ICU crates
//! implement every one); locales left out format as CLDR root, direction stays exact:
//!
//! ```sh
//! icu4x-datagen --format baked --markers all --locales en de ar --out icu_data
//! ```
//! ```toml
//! # .cargo/config.toml
//! [env]
//! ICU4X_DATA_DIR = { value = "icu_data", relative = true }
//! ```

mod ascii;
mod format;
#[cfg(feature = "icu")]
mod icu;

#[cfg(feature = "icu")]
use self::icu::fluent_number;
#[cfg(not(feature = "icu"))]
use ascii::fluent_number;

#[cfg(feature = "icu")]
type SystemFormat = IcuFormat;
#[cfg(not(feature = "icu"))]
type SystemFormat = AsciiFormat;

#[cfg(feature = "icu")]
fn system_format(locale: &Locale) -> Result<SystemFormat, I18nError> {
    IcuFormat::new(locale)
}

#[cfg(not(feature = "icu"))]
#[expect(clippy::unnecessary_wraps, reason = "same signature as the ICU build")]
fn system_format(locale: &Locale) -> Result<SystemFormat, I18nError> {
    Ok(AsciiFormat::new(locale))
}

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    ops::ControlFlow,
    sync::Arc,
};

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use parking_lot::Mutex;
use unic_langid::LanguageIdentifier;

#[cfg(feature = "icu")]
pub use self::icu::IcuFormat;
/// [`Locale`] of a BCP 47 tag literal, checked at compile time: `i18n.set_locale(&locale!("de-AT"))`.
///
/// ```
/// assert_eq!(egui_mineral_model::i18n::locale!("DE-at").to_string(), "de-AT");
/// ```
///
/// ```compile_fail
/// let _ = egui_mineral_model::i18n::locale!("not a tag!");
/// ```
pub use egui_mineral_macros::locale;
/// Typed message ids of a Fluent catalog: `messages!(mod msg = "locales/en-US.ftl")` reads the source-language
/// catalog at that path, relative to the crate root, and declares the module `msg` with one item per message.
///
/// - A message without arguments is a `const` [`Message`]: `greeting-title` is `GREETING_TITLE`.
/// - A message with arguments is a struct with one [`Arg`] field per `$variable` that is an [`IntoMessage`]: `unread-count = { $count } unread` is `UnreadCount { count }`.
/// - `CATALOG` is the file's [`Catalog`], its locale taken from the file name (`en-US.ftl`), which must be a
///   BCP 47 tag.
///
/// A message id or argument the catalog lacks does not compile. The module takes attributes and a visibility
/// (`pub(crate) mod msg = ..`); unless it is `pub`, rustc's `dead_code` lint reports every message no code uses. Translations in other locales are not read; a
/// message they lack falls back to the source catalog at runtime.
///
/// Options, comma separated after the path:
/// - `prefix = "mineral-"`: every id must start with the prefix, which the item names drop.
/// - `crate = path`: the crate that hosts `i18n` when it is reached through a re-export, e.g.
///   `egui_mineral_material::egui_mineral`.
/// - `inherit = path`: the catalog may define the messages of the `export` macro at `path` (a stylekit passes
///   `egui_mineral::core_messages`), using no argument they lack; no items are emitted for them. One it lacks
///   shows the exporting crate's source text, registered with [`I18n::add_fallback`].
/// - `complete`: with `inherit`, a missing inherited message fails the build.
/// - `export = name`: also emits the macro `name` at the crate root for `inherit`.
///
/// ```
/// use egui_mineral_model::i18n::{AsciiFormat, I18n};
///
/// egui_mineral_model::i18n::messages!(mod msg = "tests/locales/en-US.ftl");
///
/// let catalogs = [msg::CATALOG];
/// let i18n = I18n::with_format(egui_mineral_model::i18n::locale!("en-US"), AsciiFormat::default(), &catalogs)?;
/// assert_eq!(i18n.tr(msg::Unread { count: 2.into() }), "2 unread messages");
/// # Ok::<(), egui_mineral_model::i18n::I18nError>(())
/// ```
///
/// ```compile_fail
/// egui_mineral_model::i18n::messages!(mod msg = "tests/locales/en-US.ftl");
/// let _ = msg::Greet { title: "Ann".into() };
/// ```
pub use egui_mineral_macros::messages;

pub use self::{
    ascii::AsciiFormat,
    format::{
        DateFields, DateLength, DatePart, DayPeriod, HourCycle, ListKind, LocaleFormat, NameWidth, PeriodPosition,
    },
};

/// Text direction; mirrors layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum Direction {
    /// Left to right.
    #[default]
    Ltr,
    /// Right to left; horizontal layouts and arrow keys mirror.
    Rtl,
}

impl Direction {
    /// `ltr` or `rtl` by direction, for directional glyphs and signs.
    pub fn pick<T>(self, ltr: T, rtl: T) -> T {
        match self {
            Self::Ltr => ltr,
            Self::Rtl => rtl,
        }
    }

    /// Opposite direction; it places parts from the end edge.
    #[must_use]
    pub fn reversed(self) -> Self {
        match self {
            Self::Ltr => Self::Rtl,
            Self::Rtl => Self::Ltr,
        }
    }

    /// `1.0` when reading order runs left to right, `-1.0` otherwise.
    pub fn sign(self) -> f32 {
        match self {
            Self::Ltr => 1.0,
            Self::Rtl => -1.0,
        }
    }

    /// Physical sides of a logical `start` and `end` pair (margins, insets, flags).
    pub fn sides<T>(self, start: T, end: T) -> Sides<T> {
        match self {
            Self::Ltr => Sides {
                left: start,
                right: end,
            },
            Self::Rtl => Sides {
                left: end,
                right: start,
            },
        }
    }

    /// Physical column, from the left, of reading-order slot `i` among `n`.
    pub fn slot(self, i: usize, n: usize) -> usize {
        match self {
            Self::Ltr => i,
            Self::Rtl => n.saturating_sub(1).saturating_sub(i),
        }
    }
}

/// Physical left and right values of a logical pair ([`Direction::sides`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sides<T> {
    /// Value on the left edge.
    pub left: T,
    /// Value on the right edge.
    pub right: T,
}

/// Fluent message argument.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub enum Arg<'a> {
    /// Text argument.
    Str(Cow<'a, str>),
    /// Numeric argument; Fluent plural rules and number formatting apply.
    Num(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Self {
        Self::Str(Cow::Borrowed(s))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Self {
        Self::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg<'_> {
    fn from(s: String) -> Self {
        Self::Str(Cow::Owned(s))
    }
}

macro_rules! num_arg {
    (lossless: $($t:ty),*; lossy: $($l:ty),*) => {
        $(impl From<$t> for Arg<'_> {
            fn from(n: $t) -> Self {
                Self::Num(f64::from(n))
            }
        })*
        $(impl From<$l> for Arg<'_> {
            #[expect(clippy::cast_precision_loss, reason = "magnitudes beyond 2^53 round")]
            fn from(n: $l) -> Self {
                Self::Num(n as f64)
            }
        })*
    };
}
num_arg!(lossless: f64, f32, i32, i16, i8, u32, u16, u8; lossy: i64, u64, usize);

impl Arg<'_> {
    /// Clones borrowed text so the arg outlives its source.
    pub fn into_owned(self) -> Arg<'static> {
        match self {
            Self::Str(s) => Arg::Str(Cow::Owned(s.into_owned())),
            Self::Num(n) => Arg::Num(n),
        }
    }
}

/// Message arguments by name.
pub type Args<'a> = [(&'a str, Arg<'a>)];

/// Message id with its `N` arguments, generated by [`messages!`] from a catalog; [`I18n::tr`] resolves it.
///
/// There is no constructor from a string: an id the source catalog lacks does not compile. Ids only known at
/// runtime (from data or a server) are looked up with [`Localizer::message`] on the app's own localizer.
#[derive(Clone, Debug, PartialEq)]
pub struct Message<'a, const N: usize = 0> {
    id: &'static str,
    args: [(&'static str, Arg<'a>); N],
}

impl<'a, const N: usize> Message<'a, N> {
    /// Fluent message id.
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Arguments by `$variable` name.
    pub fn args(&self) -> &Args<'a> {
        &self.args
    }
}

/// Implemented by the items [`messages!`] generates: a [`Message`] itself or the arguments struct of one.
pub trait IntoMessage<'a, const N: usize> {
    /// Message id with the arguments in place.
    fn into_message(self) -> Message<'a, N>;
}

impl<'a, const N: usize> IntoMessage<'a, N> for Message<'a, N> {
    fn into_message(self) -> Self {
        self
    }
}

#[doc(hidden)]
pub mod __private {
    use super::{Arg, Catalog, Cow, Locale, Message};

    pub fn locale(tag: &'static str) -> Locale {
        tag.parse().unwrap_or_default()
    }

    pub const fn catalog(locale: &'static str, ftl: &'static str) -> Catalog {
        Catalog {
            locale: Cow::Borrowed(locale),
            ftl: Cow::Borrowed(ftl),
        }
    }

    pub const fn message<'a, const N: usize>(id: &'static str, args: [(&'static str, Arg<'a>); N]) -> Message<'a, N> {
        Message { id, args }
    }
}

messages!(
    pub mod msg = "src/i18n/en-US.ftl",
    prefix = "mineral-",
    crate = crate,
    export = model_messages
);

/// App message catalog for one locale.
pub trait Localizer: Send + Sync {
    /// Locale of the primary catalog.
    fn locale(&self) -> &Locale;
    /// `None` when the message is missing; `message.attribute` addresses a Fluent attribute. Messages without
    /// arguments are cached until the locale, localizer or catalogs change.
    fn message(&self, id: &str, args: &Args<'_>) -> Option<String>;
}

/// BCP 47 language identifier, built with [`str::parse`]; the default is the CLDR root `und`. Serializes as its
/// tag.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Locale(LanguageIdentifier);

impl std::str::FromStr for Locale {
    type Err = I18nError;

    fn from_str(tag: &str) -> Result<Self, I18nError> {
        tag.parse().map(Self).map_err(|e| I18nError::Locale {
            tag: tag.to_owned(),
            source: Some(Box::new(e)),
        })
    }
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl serde::Serialize for Locale {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Locale {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let tag = <Cow<'de, str>>::deserialize(d)?;
        tag.parse().map_err(serde::de::Error::custom)
    }
}

impl Locale {
    pub(crate) fn id(&self) -> &LanguageIdentifier {
        &self.0
    }
}

/// Failure selecting a locale or loading a message catalog.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum I18nError {
    /// Invalid or unloadable BCP 47 tag; `tag` is empty when the chain is empty.
    #[error("invalid locale `{tag}`{}", cause_suffix(source.as_deref()))]
    Locale {
        /// Offending tag.
        tag: String,
        /// Parser or data loader error, when there is one.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
    /// FTL parse or bundle error.
    #[error("ftl: {0}")]
    Resource(#[source] Box<dyn std::error::Error + Send + Sync>),
}

fn cause_suffix(source: Option<&(dyn std::error::Error + Send + Sync)>) -> String {
    source.map_or_else(String::new, |e| format!(": {e}"))
}

#[derive(Debug)]
pub(super) struct Messages(Vec<String>);

impl Messages {
    pub(super) fn boxed(
        errs: impl IntoIterator<Item = impl std::fmt::Display>,
    ) -> Box<dyn std::error::Error + Send + Sync> {
        Box::new(Self(errs.into_iter().map(|e| e.to_string()).collect()))
    }
}

impl std::fmt::Display for Messages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.join("; "))
    }
}

impl std::error::Error for Messages {}

/// [`Localizer`] over Fluent bundles with locale fallback.
pub struct FluentLocalizer {
    locale: Locale,
    bundles: Vec<FluentBundle<FluentResource>>,
}

crate::opaque_debug!(FluentLocalizer);

impl FluentLocalizer {
    /// `chain` is in fallback order; the first is the primary locale.
    ///
    /// # Errors
    /// [`I18nError::Locale`] when a locale does not parse or `chain` is empty, [`I18nError::Resource`] when FTL does not parse or register.
    pub fn new<'a>(chain: impl IntoIterator<Item = &'a Catalog>) -> Result<Self, I18nError> {
        let mut bundles = Vec::new();
        for Catalog { locale, ftl } in chain {
            let lang: LanguageIdentifier = locale.parse().map_err(|e| I18nError::Locale {
                tag: locale.to_string(),
                source: Some(Box::new(e)),
            })?;
            let res = FluentResource::try_new(ftl.to_string())
                .map_err(|(_, errs)| I18nError::Resource(Messages::boxed(errs)))?;
            let mut bundle = FluentBundle::new_concurrent(vec![lang]);
            // egui renders the default FSI/PDI isolation marks as glyph boxes.
            bundle.set_use_isolating(false);
            bundle.set_formatter(Some(fluent_number));
            bundle
                .add_builtins()
                .map_err(|e| I18nError::Resource(Messages::boxed([e])))?;
            bundle
                .add_resource(res)
                .map_err(|errs| I18nError::Resource(Messages::boxed(errs)))?;
            bundles.push(bundle);
        }
        let locale = bundles
            .first()
            .map(|b| Locale(b.locales[0].clone()))
            .ok_or_else(|| I18nError::Locale {
                tag: String::new(),
                source: None,
            })?;
        Ok(Self { locale, bundles })
    }
}

impl Localizer for FluentLocalizer {
    fn locale(&self) -> &Locale {
        &self.locale
    }

    fn message(&self, id: &str, args: &Args<'_>) -> Option<String> {
        let mut fargs = FluentArgs::new();
        for (k, v) in args {
            match v {
                Arg::Str(s) => fargs.set(*k, FluentValue::from(s.as_ref())),
                Arg::Num(n) => fargs.set(*k, FluentValue::from(*n)),
            }
        }
        let (message, attribute) = id.split_once('.').map_or((id, None), |(m, a)| (m, Some(a)));
        self.bundles.iter().find_map(|bundle| {
            let message = bundle.get_message(message)?;
            let pattern = match attribute {
                Some(a) => message.get_attribute(a)?.value(),
                None => message.value()?,
            };
            let mut errs = Vec::new();
            let out = bundle.format_pattern(pattern, Some(&fargs), &mut errs);
            if !errs.is_empty() {
                crate::sanitize::report(format_args!("fluent format errors in message {id:?}: {errs:?}"));
            }
            Some(out.into_owned())
        })
    }
}

/// Library catalog: FTL source for one locale; a library's first catalog is its source language.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Catalog {
    locale: Cow<'static, str>,
    ftl: Cow<'static, str>,
}

impl Catalog {
    /// Catalog of `locale` from the runtime-loaded source `ftl`; embedded catalogs are
    /// [`messages!`]'s `CATALOG`.
    pub fn owned(locale: &Locale, ftl: impl Into<String>) -> Self {
        Self {
            locale: Cow::Owned(locale.to_string()),
            ftl: Cow::Owned(ftl.into()),
        }
    }

    /// BCP 47 tag.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// FTL source.
    pub fn ftl(&self) -> &str {
        &self.ftl
    }
}

struct State {
    locale: Locale,
    app: Option<Arc<dyn Localizer>>,
    format: Arc<dyn LocaleFormat>,
    sources: Vec<Catalog>,
    defaults: Option<Arc<FluentLocalizer>>,
    fallback_sources: Vec<Catalog>,
    fallback: Option<Arc<FluentLocalizer>>,
    // Ids served by `fallback`, warned about once.
    fell_back: HashSet<String>,
    plain: HashMap<String, Arc<str>>,
    missing: HashSet<String>,
    generation: u64,
}

impl State {
    fn set_defaults(&mut self, defaults: Option<Arc<FluentLocalizer>>) {
        self.defaults = defaults;
        self.plain.clear();
        self.missing.clear();
        self.fell_back.clear();
        self.generation = self.generation.wrapping_add(1);
    }
}

fn negotiate(sources: &[Catalog], locale: &Locale) -> Result<Option<Arc<FluentLocalizer>>, I18nError> {
    let parsed: Vec<(LanguageIdentifier, &Catalog)> = sources
        .iter()
        .map(|catalog| {
            catalog
                .locale
                .parse()
                .map(|lang| (lang, catalog))
                .map_err(|e| I18nError::Locale {
                    tag: catalog.locale.to_string(),
                    source: Some(Box::new(e)),
                })
        })
        .collect::<Result<_, _>>()?;
    let Some((fallback, _)) = parsed.first() else {
        return Ok(None);
    };
    let fallback = fallback.clone();
    let available: Vec<LanguageIdentifier> = parsed.iter().map(|(lang, _)| lang.clone()).collect();
    let requested = [locale.0.clone()];
    let mut order: Vec<LanguageIdentifier> = fluent_langneg::negotiate_languages(
        &requested,
        &available,
        Some(&fallback),
        fluent_langneg::NegotiationStrategy::Filtering,
    )
    .into_iter()
    .cloned()
    .collect();
    if !order.contains(&fallback) {
        order.push(fallback);
    }
    let chain = order
        .iter()
        .flat_map(|lang| parsed.iter().filter(move |(l, _)| l == lang).map(|(_, c)| *c));
    Ok(Some(Arc::new(FluentLocalizer::new(chain)?)))
}

/// Active locale, formatter and message catalogs; `egui_mineral`'s runtime owns one and repaints on change.
///
/// Message lookup: app [`Localizer`], then library catalogs negotiated for the active locale
/// (the first registered catalog's locale last), then fallback catalogs ([`Self::add_fallback`], the model's own
/// messages by default) with a warning per message, then the id itself with a warning.
pub struct I18n {
    on_change: Option<Box<dyn Fn() + Send + Sync>>,
    state: Mutex<State>,
}

crate::opaque_debug!(I18n);

impl I18n {
    /// OS/browser locale, else the CLDR root (`und`), with library `catalogs`.
    ///
    /// # Errors
    /// [`I18nError::Locale`] when the root locale fails to load, [`I18nError::Resource`] when a catalog does not
    /// parse.
    pub fn new(catalogs: &[Catalog]) -> Result<Self, I18nError> {
        let system = system_locale().and_then(|l| match system_format(&l) {
            Ok(f) => Some((l, f)),
            Err(error) => {
                tracing::warn!(target: "egui_mineral", tag = %l, %error, "system locale unsupported, using root");
                None
            }
        });
        let (locale, format) = match system {
            Some(found) => found,
            None => (Locale::default(), system_format(&Locale::default())?),
        };
        Self::with_format(locale, format, catalogs)
    }

    /// `format` for `locale`, e.g. a fixed-locale [`AsciiFormat`].
    ///
    /// # Errors
    /// [`I18nError::Resource`] when a catalog does not parse.
    pub fn with_format(
        locale: Locale,
        format: impl LocaleFormat + 'static,
        catalogs: &[Catalog],
    ) -> Result<Self, I18nError> {
        for catalog in catalogs {
            FluentLocalizer::new([catalog])?;
        }
        let defaults = negotiate(catalogs, &locale)?;
        let state = State {
            locale,
            app: None,
            format: Arc::new(format),
            sources: catalogs.to_vec(),
            defaults,
            fallback_sources: vec![msg::CATALOG],
            fallback: Some(Arc::new(FluentLocalizer::new([&msg::CATALOG])?)),
            fell_back: HashSet::new(),
            plain: HashMap::new(),
            missing: HashSet::new(),
            generation: 0,
        };
        Ok(Self {
            on_change: None,
            state: Mutex::new(state),
        })
    }

    /// Calls `f` after the locale, format, localizer or catalogs change, e.g. to repaint.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.state.lock())
    }

    fn changed(&self) {
        if let Some(f) = &self.on_change {
            f();
        }
    }

    /// Switches formatting, direction and messages to `locale`.
    ///
    /// # Errors
    /// [`I18nError::Locale`] when its formatting data fails to load; a locale without baked ICU4X data formats as
    /// CLDR root.
    pub fn set_locale(&self, locale: &Locale) -> Result<(), I18nError> {
        self.switch(locale, None)
    }

    fn switch(&self, tag: &Locale, app: Option<&Arc<dyn Localizer>>) -> Result<(), I18nError> {
        let format: Arc<dyn LocaleFormat> = Arc::new(system_format(tag)?);
        // Negotiation parses catalogs: it runs outside the state lock and retries when state changed meanwhile.
        loop {
            let (sources, generation) = self.with(|s| (s.sources.clone(), s.generation));
            let defaults = negotiate(&sources, tag)?;
            let applied = self.with(|s| {
                if s.generation != generation {
                    return false;
                }
                tag.clone_into(&mut s.locale);
                s.format = Arc::clone(&format);
                if app.is_some() {
                    s.app = app.cloned();
                }
                s.set_defaults(defaults);
                true
            });
            if applied {
                break;
            }
        }
        self.changed();
        Ok(())
    }

    /// Installs the app catalog and switches to its locale.
    ///
    /// # Errors
    /// As [`Self::set_locale`] for the locale of `localizer`.
    pub fn set_localizer(&self, localizer: impl Localizer + 'static) -> Result<(), I18nError> {
        let tag = localizer.locale().clone();
        let app: Arc<dyn Localizer> = Arc::new(localizer);
        self.switch(&tag, Some(&app))
    }

    /// App catalog set by [`Self::set_localizer`]; `None` while only library catalogs are registered.
    pub fn localizer(&self) -> Option<Arc<dyn Localizer>> {
        self.with(|s| s.app.clone())
    }

    /// Overrides formatting (e.g. [`AsciiFormat`]); keeps messages.
    pub fn set_format(&self, format: impl LocaleFormat + 'static) {
        self.with(|s| {
            s.format = Arc::new(format);
            s.generation = s.generation.wrapping_add(1);
        });
        self.changed();
    }

    /// Registers a library catalog after construction; duplicates are ignored.
    ///
    /// # Errors
    /// As [`FluentLocalizer::new`] for the catalog.
    pub fn add_resource(&self, catalog: &Catalog) -> Result<(), I18nError> {
        FluentLocalizer::new([catalog])?;
        let added = loop {
            let snapshot = self.with(|s| {
                let known = s.sources.contains(catalog);
                (!known).then(|| (s.sources.clone(), s.locale.clone(), s.generation))
            });
            let Some((mut sources, locale, generation)) = snapshot else {
                break false;
            };
            sources.push(catalog.clone());
            let defaults = negotiate(&sources, &locale)?;
            let applied = self.with(|s| {
                if s.generation != generation {
                    return false;
                }
                s.sources = sources;
                s.set_defaults(defaults);
                true
            });
            if applied {
                break true;
            }
        };
        if added {
            self.changed();
        }
        Ok(())
    }

    /// Registers the source catalog of a library's messages, consulted after every negotiated catalog, so a message
    /// an app or kit catalog lacks shows its source text instead of its id; duplicates are ignored.
    ///
    /// # Errors
    /// As [`FluentLocalizer::new`] for the catalog.
    pub fn add_fallback(&self, catalog: &Catalog) -> Result<(), I18nError> {
        let mut sources = self.with(|s| s.fallback_sources.clone());
        if sources.contains(catalog) {
            return Ok(());
        }
        sources.push(catalog.clone());
        let fallback = Arc::new(FluentLocalizer::new(&sources)?);
        self.with(|s| {
            if !s.fallback_sources.contains(catalog) {
                s.fallback_sources.push(catalog.clone());
                s.fallback = Some(Arc::clone(&fallback));
                s.set_defaults(s.defaults.clone());
            }
        });
        self.changed();
        Ok(())
    }

    /// Changes whenever the locale, format or catalogs change; keys caches of localized output.
    pub fn revision(&self) -> u64 {
        self.with(|s| s.generation)
    }

    /// Active locale.
    pub fn locale(&self) -> Locale {
        self.with(|s| s.locale.clone())
    }

    /// Active formatter for dates, times, numbers and lists.
    pub fn format(&self) -> Arc<dyn LocaleFormat> {
        self.with(|s| s.format.clone())
    }

    /// Active text direction.
    pub fn direction(&self) -> Direction {
        self.with(|s| s.format.direction())
    }

    /// Text of `message` in the active locale: `i18n.tr(msg::CLOSE)`, `i18n.tr(msg::MinLength { min: 8.into() })`.
    pub fn tr<'a, const N: usize>(&self, message: impl IntoMessage<'a, N>) -> String {
        let message = message.into_message();
        self.lookup(message.id, &message.args)
    }

    /// Fluent attribute `attribute` of `message`, e.g. a form field's `.supporting`; `None` when missing.
    pub fn attribute<'a>(&self, message: impl IntoMessage<'a, 0>, attribute: &str) -> Option<String> {
        self.resolve(&format!("{}.{attribute}", message.into_message().id), &[], false)
    }

    pub(crate) fn message(&self, id: &str) -> Option<String> {
        self.resolve(id, &[], false)
    }

    pub(crate) fn lookup(&self, id: &str, args: &Args<'_>) -> String {
        self.resolve(id, args, true).unwrap_or_else(|| id.to_owned())
    }

    fn resolve(&self, id: &str, args: &Args<'_>, required: bool) -> Option<String> {
        // Snapshot under one lock; messages format outside it, an app localizer may call back in.
        let snapshot = self.with(|s| {
            if s.missing.contains(id) {
                return ControlFlow::Break(None);
            }
            match s.plain.get(id).filter(|_| args.is_empty()) {
                Some(m) => ControlFlow::Break(Some(Arc::clone(m))),
                None => ControlFlow::Continue((s.app.clone(), s.defaults.clone(), s.fallback.clone(), s.generation)),
            }
        });
        let (app, defaults, fallback, generation) = match snapshot {
            ControlFlow::Continue(snapshot) => snapshot,
            ControlFlow::Break(cached) => return cached.map(|m| m.to_string()),
        };
        let mut found = app
            .and_then(|a| a.message(id, args))
            .or_else(|| defaults.and_then(|d| d.message(id, args)));
        if found.is_none() {
            found = fallback.and_then(|f| f.message(id, args));
            if found.is_some() && required {
                self.with(|s| {
                    if s.fell_back.insert(id.to_owned()) {
                        tracing::warn!(target: "egui_mineral", id, "message missing from the catalogs, showing its source text");
                    }
                });
            }
        }
        // Messages with arguments are not cached: only a miss or a plain message takes the lock again.
        if found.is_none() || args.is_empty() {
            let plain = found.as_deref().map(Arc::<str>::from);
            self.with(|s| {
                if s.generation != generation {
                    return;
                }
                match plain {
                    None => {
                        if required {
                            tracing::warn!(target: "egui_mineral", id, "missing message");
                        }
                        s.missing.insert(id.to_owned());
                    }
                    Some(m) => {
                        s.plain.insert(id.to_owned(), m);
                    }
                }
            });
        }
        found
    }
}

/// OS locale; `None` when unknown or not a valid language identifier.
pub fn system_locale() -> Option<Locale> {
    sys_locale::get_locale().and_then(|l| l.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_maps_logical_pairs_to_sides() {
        assert_eq!(
            Direction::Rtl.sides("start", "end"),
            Sides {
                left: "end",
                right: "start"
            }
        );
        assert_eq!((Direction::Ltr.slot(1, 7), Direction::Rtl.slot(1, 7)), (1, 5));
        assert_eq!(Direction::Rtl.pick('<', '>'), '>');
    }

    #[test]
    fn errors_carry_their_cause() {
        use std::error::Error;

        let bad_tag = FluentLocalizer::new([&__private::catalog("not a tag!", "a = b")]).unwrap_err();
        assert!(matches!(&bad_tag, I18nError::Locale { tag, .. } if tag == "not a tag!"));
        assert!(bad_tag.source().is_some(), "the parser error is the source");

        let bad_ftl = FluentLocalizer::new([&__private::catalog("en", "= no id")]).unwrap_err();
        assert!(matches!(bad_ftl, I18nError::Resource(_)));
        assert!(bad_ftl.source().is_some());

        let empty = FluentLocalizer::new(std::iter::empty::<&Catalog>()).unwrap_err();
        assert!(matches!(&empty, I18nError::Locale { tag, .. } if tag.is_empty()));
        assert!(empty.source().is_none(), "an empty chain has no cause");
    }

    #[test]
    fn fallback_and_args() {
        let l = FluentLocalizer::new(&[
            __private::catalog("de", "hello = Hallo { $name }!"),
            __private::catalog("en", "hello = Hello { $name }!\nbye = Bye"),
        ])
        .unwrap();
        assert_eq!(
            l.message("hello", &[("name", "Ann".into())]).as_deref(),
            Some("Hallo Ann!")
        );
        assert_eq!(l.message("bye", &[]).as_deref(), Some("Bye"));
        assert_eq!(l.message("missing", &[]), None);
    }

    #[test]
    fn library_catalog_negotiation() {
        let i18n = I18n::new(&[]).unwrap();
        assert_eq!(
            i18n.lookup("mineral-submit", &[]),
            "mineral-submit",
            "no catalog: the id"
        );
        i18n.add_resource(&__private::catalog(
            "en-US",
            "mineral-submit = Submit\nmineral-number = Enter a number\nmineral-percent = { NUMBER($value, maximumFractionDigits: 0) }%",
        ))
        .unwrap();
        i18n.add_resource(&__private::catalog("de", "mineral-submit = Absenden"))
            .unwrap();
        assert!(
            i18n.add_resource(&Catalog::owned(&crate::i18n::locale!("fr"), "broken = {"))
                .is_err()
        );
        i18n.set_locale(&crate::i18n::locale!("de-AT")).unwrap();
        assert_eq!(i18n.lookup("mineral-submit", &[]), "Absenden");
        assert_eq!(
            i18n.lookup("mineral-number", &[]),
            "Enter a number",
            "source catalog fills gaps"
        );
        i18n.set_locale(&crate::i18n::locale!("fr")).unwrap();
        assert_eq!(i18n.lookup("mineral-submit", &[]), "Submit");
        assert_eq!(
            i18n.lookup("mineral-percent", &[("value", 42.4.into())]),
            "42%",
            "builtin NUMBER"
        );
        i18n.set_locale(&crate::i18n::locale!("ar")).unwrap();
        assert_eq!(i18n.direction(), Direction::Rtl);
    }

    #[test]
    fn plain_messages_resolve_once_per_localizer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Counting(Arc<AtomicUsize>, &'static str);
        impl Localizer for Counting {
            fn locale(&self) -> &Locale {
                static EN: std::sync::LazyLock<Locale> = std::sync::LazyLock::new(|| crate::i18n::locale!("en"));
                &EN
            }
            fn message(&self, id: &str, args: &Args<'_>) -> Option<String> {
                self.0.fetch_add(1, Ordering::Relaxed);
                (id != "gone").then(|| format!("{}{}", self.1, args.len()))
            }
        }
        let i18n = I18n::new(&[]).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        i18n.set_localizer(Counting(calls.clone(), "a")).unwrap();
        assert_eq!(i18n.lookup("m", &[]), "a0");
        assert_eq!(i18n.lookup("m", &[]), "a0");
        assert_eq!(calls.load(Ordering::Relaxed), 1, "cached");
        assert_eq!(i18n.lookup("m", &[("n", 1.into())]), "a1");
        assert_eq!(i18n.lookup("m", &[("n", 1.into())]), "a1");
        assert_eq!(calls.load(Ordering::Relaxed), 3, "arguments are not cached");
        assert_eq!(i18n.lookup("gone", &[("n", 1.into())]), "gone");
        assert_eq!(i18n.lookup("gone", &[]), "gone");
        assert_eq!(calls.load(Ordering::Relaxed), 4, "a missing id is looked up once");
        i18n.set_localizer(Counting(calls, "b")).unwrap();
        assert_eq!(i18n.lookup("m", &[]), "b0", "a new localizer drops the cache");
    }

    #[test]
    fn added_catalog_notifies() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let changes = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&changes);
        let i18n = I18n::new(&[__private::catalog("en-US", "greeting = One")])
            .unwrap()
            .on_change(move || {
                seen.fetch_add(1, Ordering::Relaxed);
            });
        assert_eq!(changes.load(Ordering::Relaxed), 0);
        i18n.add_resource(&__private::catalog("en-US", "farewell = Two"))
            .unwrap();
        assert_eq!(changes.load(Ordering::Relaxed), 1, "a new catalog notifies");
        assert_eq!(i18n.lookup("farewell", &[]), "Two");
    }

    #[test]
    fn invalid_catalog_fails_construction() {
        assert!(I18n::new(&[__private::catalog("en", "broken = {")]).is_err());
    }

    #[test]
    fn locale_parses_canonical_tags_and_round_trips() {
        assert!("not a tag!".parse::<Locale>().is_err());
        let de: Locale = "DE-at".parse().unwrap();
        assert_eq!(de.to_string(), "de-AT");
        assert_eq!(Locale::default().to_string(), "und");
        let tag = serde::de::value::StrDeserializer::<serde::de::value::Error>::new("de-AT");
        assert_eq!(<Locale as serde::Deserialize>::deserialize(tag).unwrap(), de);
    }
}
