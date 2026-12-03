//! Fluent catalogs: [`FluentLocalizer`] and locale negotiation.

use std::sync::Arc;

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use unic_langid::LanguageIdentifier;

#[cfg(not(feature = "icu"))]
use super::ascii::fluent_number;
#[cfg(feature = "icu")]
use super::icu::fluent_number;
use super::{Arg, Args, Catalog, I18nError, Locale, Localizer, Messages};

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
            .map(|b| Locale::from_id(b.locales[0].clone()))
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

pub(super) fn negotiate(sources: &[Catalog], locale: &Locale) -> Result<Option<Arc<dyn Localizer>>, I18nError> {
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
    let requested = [locale.id().clone()];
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
