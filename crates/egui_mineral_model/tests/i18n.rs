//! Library message fallback.
#![cfg(feature = "fluent")]

use egui_mineral_model::i18n::{Catalog, I18n, locale, messages, msg};

// Missing inherited messages compile without `complete`.
messages!(pub mod partial = "tests/locales/en-US.ftl", inherit = egui_mineral_model::model_messages);

#[test]
fn missing_messages_show_their_source_text() {
    let i18n = I18n::new(&[partial::CATALOG]).expect("catalog parses");
    assert_eq!(i18n.tr(msg::REQUIRED), "This field is required", "the model's own text");
    i18n.add_resource(&Catalog::owned(&locale!("de"), "mineral-required = Pflichtfeld"))
        .expect("catalog parses");
    i18n.set_locale(&locale!("de")).expect("locale loads");
    assert_eq!(
        i18n.tr(msg::REQUIRED),
        "Pflichtfeld",
        "a catalog wins over the fallback"
    );
    i18n.add_fallback(&Catalog::owned(&locale!("en"), "hello = Library hello"))
        .expect("catalog parses");
    assert_eq!(i18n.tr(partial::HELLO), "Hello", "the registered catalog still wins");
}
