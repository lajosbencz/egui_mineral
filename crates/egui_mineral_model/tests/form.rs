//! `#[derive(Form)]` id patterns and field visitors.

use egui_mineral_model::{
    form::{
        FieldInput, FieldKey, FieldKind, Form, FormModel, ListKey, NestedKey, VisitField, VisitFields, VisitList,
        VisitNested,
    },
    i18n::{Args, AsciiFormat, I18n, Locale, Localizer, locale},
};

struct Table(Locale);

impl Localizer for Table {
    fn locale(&self) -> &Locale {
        &self.0
    }

    fn message(&self, id: &str, _: &Args<'_>) -> Option<String> {
        match id {
            "Label.Trip.StartDate" => Some("Departure".to_owned()),
            "help.trip.start-date" => Some("Local time".to_owned()),
            _ => None,
        }
    }
}

#[derive(Default, Form)]
#[form(ids = "Label.{Type}.{Field}", help_ids = "help.{type-kebab}.{field-kebab}")]
struct Trip {
    start_date: String,
    #[form(label = "Own", supporting = "Own help")]
    own: String,
    r#type: String,
    #[form(nested)]
    stop: Stop,
    #[form(list)]
    legs: Vec<Stop>,
}

#[derive(Default, Form)]
#[form(ids = "{type}_{field}")]
struct Stop {
    place_name: String,
}

// (label, help) of each leaf; nested values and lists by key name.
struct Texts<'a, T> {
    value: &'a T,
    i18n: &'a I18n,
    out: Vec<(String, Option<String>)>,
}

impl<T, V: FieldInput, Kd: FieldKind<V>> VisitField<T, V, Kd> for Texts<'_, T> {
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>) {
        let spec = key.spec(self.value);
        let help = spec.supporting_label().and_then(|l| l.optional(self.i18n));
        self.out.push((spec.label().text(self.i18n), help));
    }
}

impl<T, U> VisitNested<T, U> for Texts<'_, T> {
    fn visit_nested(&mut self, key: NestedKey<T, U>) {
        self.out
            .push((format!("nested {}", egui_mineral_model::form::KeyName::name(key)), None));
    }
}

impl<T, U> VisitList<T, U> for Texts<'_, T> {
    fn visit_list(&mut self, key: ListKey<T, U>) {
        self.out
            .push((format!("list {}", egui_mineral_model::form::KeyName::name(key)), None));
    }
}

fn texts<T: for<'a> VisitFields<Texts<'a, T>>>(value: &T, i18n: &I18n) -> Vec<(String, Option<String>)> {
    let mut texts = Texts {
        value,
        i18n,
        out: Vec::new(),
    };
    value.visit_all(&mut texts);
    texts.out
}

fn i18n() -> I18n {
    let i18n = I18n::with_format(locale!("en-US"), AsciiFormat::default(), &[]).expect("i18n");
    i18n.set_localizer(Table(locale!("en-US"))).expect("localizer");
    i18n
}

#[test]
fn id_patterns_label_fields_from_the_app_table() {
    let i18n = i18n();
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(
        texts(&Trip::default(), &i18n),
        [
            ("Departure".to_owned(), some("Local time")),
            ("Own".to_owned(), some("Own help")),
            ("Label.Trip.Type".to_owned(), None),
            ("nested stop".to_owned(), None),
            ("list legs".to_owned(), None),
        ],
        "a missing label shows its id, a missing help line hides"
    );
    assert_eq!(texts(&Stop::default(), &i18n), [("Stop_place_name".to_owned(), None)]);
}

#[test]
fn visitors_see_fields_in_declaration_order() {
    let trip = Trip::default();
    assert_eq!(VisitFields::<Texts<'_, Trip>>::field_count(&trip), 5);
    assert!(trip.report(&AsciiFormat::default()).is_valid());
}
