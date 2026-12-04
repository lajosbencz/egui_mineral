//! `#[derive(Form)]` id patterns and field visitors.

use egui_mineral_model::{
    form::{
        FieldKey, FieldKind, FieldValue, Form, FormContext, FormModel, KeyName, Label, ListEdit, ListKey, NestedKey,
        VariantKey, VisitField, VisitFields, VisitList, VisitNested, VisitSection, VisitVariant,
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
    #[form(nested, section = "Route")]
    stop: Stop,
    #[form(list)]
    legs: Vec<Stop>,
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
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

impl<T: FormModel<Context = ()>, V: FieldValue, Kd: FieldKind<V>> VisitField<T, V, Kd> for Texts<'_, T> {
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>) {
        let spec = key.spec(self.value, &());
        let help = spec.supporting_label().and_then(|l| l.optional(self.i18n));
        self.out.push((spec.label().text(self.i18n), help));
    }
}

impl<T: FormModel, U: FormModel> VisitNested<T, U> for Texts<'_, T> {
    fn visit_nested(&mut self, key: NestedKey<T, U>) {
        self.out.push((format!("nested {}", key.name()), None));
    }
}

impl<T: FormModel> VisitSection<T> for Texts<'_, T> {
    fn visit_section(&mut self, key: impl KeyName<Owner = T>, title: Label) {
        self.out
            .push((format!("section {} {}", key.name(), title.text(self.i18n)), None));
    }
}

impl<E: FormModel, P: FormModel> VisitVariant<E, P> for Texts<'_, E> {
    fn visit_variant(&mut self, key: VariantKey<E, P>) {
        self.out.push((format!("variant {}", key.name()), None));
    }
}

impl<T: FormModel, U: FormModel> VisitList<T, U> for Texts<'_, T> {
    fn visit_list(&mut self, key: ListKey<T, U>) {
        self.out.push((format!("list {}", key.name()), None));
    }
}

fn texts<T: for<'a> VisitFields<Texts<'a, T>>>(value: &T, i18n: &I18n) -> Vec<(String, Option<String>)> {
    let mut texts = Texts {
        value,
        i18n,
        out: Vec::new(),
    };
    T::visit_all(&mut texts);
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
            ("section stop Route".to_owned(), None),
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
    assert_eq!(<Trip as VisitFields<Texts<'_, Trip>>>::FIELD_COUNT, 5);
    assert!(trip.report(&AsciiFormat::default()).is_valid());
}

#[derive(FormContext)]
struct Role {
    admin: bool,
}

#[derive(Default, Form)]
#[form(context = Role)]
struct Account {
    #[form(required)]
    name: String,
    #[form(required, show_if = context.admin)]
    quota: String,
    #[form(required, enabled_if = context.admin)]
    note: String,
    #[form(nested)]
    stop: Stop,
    #[form(nested)]
    owner: Owner,
}

#[derive(Default, Form)]
#[form(context = Role)]
struct Owner {
    #[form(required, show_if = context.admin)]
    email: String,
}

#[test]
fn context_conditions_read_the_form_context() {
    let a = Account::default();
    let user = a.report_with(&Role { admin: false }, &AsciiFormat::default());
    let keys = Account::KEYS;
    assert!(user.error(keys.name).is_some());
    assert!(user.error(keys.quota).is_none(), "hidden for a non-admin");
    assert!(user.error(keys.note).is_none(), "disabled fields skip their rules");
    assert!(
        user.error(keys.owner.then(Owner::KEYS.email)).is_none(),
        "nested values share the context"
    );
    let admin = a.report_with(&Role { admin: true }, &AsciiFormat::default());
    assert!(admin.error(keys.quota).is_some() && admin.error(keys.note).is_some());
    assert!(admin.error(keys.owner.then(Owner::KEYS.email)).is_some());
    assert!(keys.note.spec(&a, &Role { admin: false }).is_disabled());
    assert!(!keys.note.spec(&a, &Role { admin: true }).is_disabled());
    assert!(!keys.quota.is_visible(&a, &Role { admin: false }));
}

#[derive(Default, Form)]
struct Card {
    #[form(required)]
    number: String,
}

#[derive(Default, Form)]
struct Bank {
    #[form(required)]
    iban: String,
}

#[derive(Form)]
enum Payment {
    Card(Card),
    BankTransfer(Bank),
    Cash,
}

#[derive(Form)]
struct Order {
    #[form(nested)]
    payment: Payment,
}

#[test]
fn enum_forms_check_the_active_variant_only() {
    let number = Order::KEYS.payment.then(Payment::KEYS.card).then(Card::KEYS.number);
    let iban = Order::KEYS
        .payment
        .then(Payment::KEYS.bank_transfer)
        .then(Bank::KEYS.iban);
    let fmt = AsciiFormat::default();
    let card = Order {
        payment: Payment::Card(Card::default()),
    }
    .report(&fmt);
    assert!(card.error(&number).is_some() && card.error(&iban).is_none());
    let bank = Order {
        payment: Payment::BankTransfer(Bank::default()),
    }
    .report(&fmt);
    assert!(bank.error(&number).is_none() && bank.error(&iban).is_some());
    assert_eq!(format!("{iban:?}"), r#"FieldPath("payment-bank-transfer-iban")"#);
    assert!(Order { payment: Payment::Cash }.report(&fmt).is_valid());
    assert_eq!(
        <Payment as VisitFields<Texts<'_, Payment>>>::FIELD_COUNT,
        2,
        "payload variants only"
    );
}

struct Export {
    unit: String,
    formats: Vec<(String, String)>,
}

#[derive(Default, Form)]
#[form(context = Export)]
struct ExportForm {
    #[form(label = format!("Width ({})", context.unit))]
    width: String,
    #[form(choices = context.formats.clone())]
    format: Option<String>,
}

#[test]
fn spec_expressions_read_the_form_context() {
    let i18n = i18n();
    let cx = Export {
        unit: "mm".into(),
        formats: vec![("png".into(), "PNG".into()), ("svg".into(), "SVG".into())],
    };
    let f = ExportForm::default();
    let width = ExportForm::KEYS.width.spec(&f, &cx);
    assert_eq!(width.label().text(&i18n), "Width (mm)");
    let format = ExportForm::KEYS.format.spec(&f, &cx);
    assert_eq!(format.options().items().len(), 2);
}

#[derive(Debug)]
enum Steps {}

#[derive(Debug, Default, PartialEq)]
struct StepOptions {
    count: u8,
}

impl FieldKind<u8> for Steps {
    type Options = StepOptions;
}

#[derive(Default, Form)]
struct Wizard {
    #[form(message = "wizard-step", supporting_message = "wizard-step-help")]
    #[form(kind = Steps, with_options = StepOptions { count: 4 })]
    step: u8,
}

#[test]
fn message_labels_and_app_kind_options() {
    let spec = Wizard::KEYS.step.spec(&Wizard::default(), &());
    assert_eq!(spec.label(), &Label::Message("wizard-step"));
    assert_eq!(spec.supporting_label(), Some(&Label::Message("wizard-step-help")));
    assert_eq!(spec.options(), &StepOptions { count: 4 });
}

struct Shop {
    owner: Role,
}

impl egui_mineral_model::form::Provide<Role> for Shop {
    fn provide(&self) -> &Role {
        &self.owner
    }
}

#[derive(Default, Form)]
#[form(context = Shop)]
struct Storefront {
    #[form(nested)]
    owner: Owner,
}

#[test]
fn a_nested_value_reads_the_part_of_the_context_its_parent_provides() {
    let s = Storefront::default();
    let report = |admin| s.report_with(&Shop { owner: Role { admin } }, &AsciiFormat::default());
    let email = Storefront::KEYS.owner.then(Owner::KEYS.email);
    assert!(report(true).error(email.clone()).is_some());
    assert!(report(false).error(email).is_none());
}

#[test]
fn choices_translate_their_labels_in_order() {
    use egui_mineral_model::form::Choices;
    let i18n = I18n::with_format(locale!("en-US"), AsciiFormat::default(), &[]).expect("i18n");
    i18n.set_localizer(Table(locale!("en-US"))).expect("localizer");
    let choices: Choices<u8> = [(2, Label::Message("Label.Trip.StartDate")), (1, Label::from("Plain"))]
        .into_iter()
        .collect();
    assert_eq!(
        choices.localized(&i18n),
        vec![(2, "Departure".to_owned()), (1, "Plain".to_owned())]
    );
}

mod foreign {
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(crate) enum Align {
        #[default]
        Start,
        End,
    }
}

#[derive(Default, Form)]
struct Layout {
    #[form(choices = [(foreign::Align::Start, "Start"), (foreign::Align::End, "End")])]
    align: foreign::Align,
    #[form(required, choices = [(foreign::Align::Start, "Start"), (foreign::Align::End, "End")])]
    anchor: Option<foreign::Align>,
}

#[test]
fn a_type_without_form_impls_is_a_pick_and_its_option_can_be_required() {
    let mut layout = Layout::default();
    let report = layout.report(&AsciiFormat::default());
    assert!(report.error(Layout::KEYS.anchor).is_some(), "None is blank");
    assert_eq!(Layout::KEYS.align.spec(&layout, &()).options().items().len(), 2);
    layout.anchor = Some(foreign::Align::End);
    assert!(layout.report(&AsciiFormat::default()).is_valid());
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize, Form)]
#[form(edit(derive(serde::Serialize, serde::Deserialize)))]
struct Leg {
    name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
#[form(edit(derive(serde::Serialize, serde::Deserialize)))]
struct Route {
    title: String,
    #[form(nested)]
    first: Leg,
    #[form(list)]
    legs: Vec<Leg>,
}

#[test]
fn edits_apply_and_their_inverses_undo_them() {
    let leg = |n: &str| Leg { name: n.to_owned() };
    let before = Route {
        title: "a".into(),
        first: leg("x"),
        legs: vec![leg("p"), leg("q")],
    };
    let edits = [
        RouteEdit::Title("b".into()),
        RouteEdit::First(LegEdit::Name("y".into())),
        RouteEdit::Legs(ListEdit::Item {
            index: 1,
            edit: LegEdit::Name("r".into()),
        }),
        RouteEdit::Legs(ListEdit::Removed { index: 0 }),
        RouteEdit::Legs(ListEdit::Inserted {
            index: 1,
            item: leg("s"),
        }),
        RouteEdit::Legs(ListEdit::Moved { from: 1, to: 0 }),
    ];
    let mut route = before.clone();
    let inverses: Vec<_> = edits.iter().cloned().filter_map(|e| route.apply(e)).collect();
    assert_eq!(inverses.len(), edits.len());
    assert_eq!(
        route,
        Route {
            title: "b".into(),
            first: leg("y"),
            legs: vec![leg("s"), leg("r")],
        }
    );
    for inverse in inverses.into_iter().rev() {
        route.apply(inverse);
    }
    assert_eq!(route, before, "the removed item comes back");
    assert_eq!(route.apply(RouteEdit::Legs(ListEdit::Removed { index: 9 })), None);
    let json = serde_json::to_string(&edits).unwrap_or_default();
    let back: Vec<RouteEdit> = serde_json::from_str(&json).unwrap_or_default();
    assert_eq!(back, edits);
}

#[derive(Default, Form)]
#[form(defaults(commit_on_submit, on = Blur))]
struct Defaults {
    name: String,
    #[form(commit_on_submit = false, on = Change)]
    live: String,
}

#[test]
fn type_defaults_start_every_field_and_field_options_override_them() {
    let d = Defaults::default();
    let name = Defaults::KEYS.name.spec(&d, &());
    assert!(name.commits_on_submit());
    assert_eq!(name.validates_on(), egui_mineral_model::form::ValidateOn::Blur);
    let live = Defaults::KEYS.live.spec(&d, &());
    assert!(!live.commits_on_submit());
    assert_eq!(live.validates_on(), egui_mineral_model::form::ValidateOn::Change);
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Lever {
    #[form(range = 0.0..=360.0, check = egui_mineral_model::form::NumberRange::at_most(360.0))]
    angle: f64,
}

#[derive(Default, Form)]
struct Emitter {
    #[form(nested)]
    array: Option<Lever>,
}

#[test]
fn optional_nested_values_validate_while_present_and_edits_apply_with_inverses() {
    use egui_mineral_model::form::OptionEdit;
    let locale = egui_mineral_model::i18n::AsciiFormat::default();
    let mut e = Emitter::default();
    assert!(e.report(&locale).first_invalid().is_none());
    assert_eq!(
        Emitter::KEYS.array.edit(OptionEdit::Set(None)),
        Some(EmitterEdit::Array(OptionEdit::Set(None)))
    );

    let undo_set = e.apply(EmitterEdit::Array(OptionEdit::Set(Some(Lever { angle: 400.0 }))));
    assert_eq!(
        e.report(&locale).first_invalid(),
        Some(&Emitter::KEYS.array.then(Lever::KEYS.angle))
    );
    let undo_angle = e.apply(EmitterEdit::Array(OptionEdit::Inner(LeverEdit::Angle(90.0))));
    assert_eq!(
        undo_angle,
        Some(EmitterEdit::Array(OptionEdit::Inner(LeverEdit::Angle(400.0))))
    );
    assert_eq!(e.array, Some(Lever { angle: 90.0 }));

    e.apply(EmitterEdit::Array(OptionEdit::Set(None)));
    assert_eq!(
        e.apply(EmitterEdit::Array(OptionEdit::Inner(LeverEdit::Angle(1.0)))),
        None,
        "nothing inside"
    );
    assert_eq!(undo_set, Some(EmitterEdit::Array(OptionEdit::Set(None))));
}
