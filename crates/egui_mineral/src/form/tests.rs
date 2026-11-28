use std::cell::RefCell;

use super::*;
use crate::{
    range::RangeModel,
    test_support::{TestKit, en_us, harness},
};

crate::i18n::messages!(mod tmsg = "src/form/tests.ftl", crate = crate);

thread_local! {
    // (salt key, label, required) of each field a widget showed.
    static SHOWN: RefCell<Vec<(String, String, bool)>> = const { RefCell::new(Vec::new()) };
}

fn shown() -> Vec<(String, String, bool)> {
    SHOWN.with_borrow_mut(std::mem::take)
}

fn record<V: FieldInput, Kd: FieldKind<V>>(
    ui: &mut MineralUi<'_, TestKit>,
    f: &mut FieldCtx<'_, V, Kd>,
) -> egui::Response {
    SHOWN.with_borrow_mut(|s| s.push((f.salt().key().to_owned(), f.label().to_owned(), f.required())));
    ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
}

impl<V: FieldInput, Kd: FieldKind<V>> FieldWidget<Kd, V> for TestKit {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, V, Kd>) -> egui::Response {
        record(ui, f)
    }
}

impl DynWidgets for TestKit {
    const WIDGETS: DynTable<Self> = DynTable {
        text: Some(FieldWidget::show),
        check: Some(FieldWidget::show),
        switch: Some(FieldWidget::show),
        number: Some(FieldWidget::show),
        slider: Some(FieldWidget::show),
        date: Some(FieldWidget::show),
        pick: Some(FieldWidget::show),
        multi_pick: Some(FieldWidget::show),
    };
}

#[expect(clippy::ptr_arg, reason = "a `Validator<String>` callback takes `&String`")]
fn is_email(e: &String, _: &dyn LocaleFormat) -> Result<(), ValidationError> {
    if e.contains('@') {
        Ok(())
    } else {
        Err(ValidationError::new("email", "Not an email"))
    }
}

#[derive(Default, Form)]
#[form(check = Self::cross)]
struct Signup {
    #[form(label = "Email", required, check = is_email)]
    email: String,
    #[form(required, check = MinLength(3), masked, on = Change)]
    pw: String,
    #[form(label = "Repeat", masked)]
    pw2: String,
    #[form(label = "Extra", kind = Switch)]
    extra: bool,
    #[form(kind = Date)]
    start: Option<crate::date::Date>,
    #[form(skip)]
    need_extra: bool,
}

impl Signup {
    fn cross(&self, v: &mut Validation<'_, Self>) {
        if self.pw != self.pw2 {
            v.error(Self::PW2, ValidationError::new("mismatch", "Passwords differ"));
        }
        if self.need_extra {
            v.field(Self::EXTRA).required();
        }
    }

    fn valid() -> Self {
        Self {
            email: "a@b".into(),
            pw: "abc".into(),
            pw2: "abc".into(),
            ..Self::default()
        }
    }
}

fn code(state: &FormState, path: impl Into<FieldPath>) -> Option<String> {
    state.field(path)?.error().map(|e| e.code.to_string())
}

#[test]
fn derive_declares_keys_rules_and_presentation() {
    assert_eq!((Signup::EMAIL.name(), Signup::EXTRA.index()), ("email", 3));
    let r = Signup::default().report(&en_us());
    assert_eq!(r.first_invalid(), Some(&Signup::EMAIL.into()));
    assert!(r.is_required(Signup::EMAIL) && r.is_required(Signup::PW) && !r.is_required(Signup::PW2));
    assert_eq!(
        r.error(Signup::EMAIL).map(|e| e.code.as_ref()),
        Some(i18n::msg::REQUIRED.id())
    );
    assert!(Signup::valid().report(&en_us()).is_valid());

    let s = Signup::default();
    let pw = Signup::PW.spec(&s);
    assert_eq!(
        pw.label(),
        &Label::from("Pw"),
        "labels default to the humanized field name"
    );
    assert!(pw.options().masked);
    assert_eq!(pw.validates_on(), ValidateOn::Change);
    assert_eq!(Signup::EMAIL.spec(&s).label(), &Label::from("Email"));
    let _: FieldKey<Signup, bool, kind::Switch> = Signup::EXTRA;
    let _: FieldKey<Signup, Option<crate::date::Date>, kind::Date> = Signup::START;
    let _: FieldKey<Signup, String, kind::Text> = Signup::EMAIL;
}

#[derive(Form)]
struct Item {
    #[form(check = NumberRange::at_least(1.0))]
    qty: u32,
}

#[derive(Form)]
#[form(check = Self::non_empty)]
struct Order {
    #[form(nested)]
    main_item: Item,
    #[form(list)]
    items: Vec<Item>,
}

impl Order {
    fn non_empty(&self, v: &mut Validation<'_, Self>) {
        if self.items.is_empty() {
            v.form_error(ValidationError::new("empty", "No items"));
        }
    }
}

#[test]
fn nested_and_list_paths_report_headless() {
    let order = Order {
        main_item: Item { qty: 0 },
        items: vec![Item { qty: 2 }, Item { qty: 0 }],
    };
    let r = order.report(&en_us());
    let first = r.first_invalid().expect("invalid");
    assert_eq!(*first, Order::MAIN_ITEM.then(Item::QTY));
    assert_eq!(first.salt().key(), "main-item-qty");
    assert!(first.starts_with(&Order::MAIN_ITEM.into()));
    assert!(r.error(Order::ITEMS.at(1).then(Item::QTY)).is_some());
    assert!(r.error(Order::ITEMS.at(0).then(Item::QTY)).is_none());
    let empty = Order {
        main_item: Item { qty: 1 },
        items: Vec::new(),
    }
    .report(&en_us());
    assert_eq!(empty.form_error().map(|e| e.code.as_ref()), Some("empty"));
}

#[derive(Default, Form)]
#[form(messages = tmsg)]
struct Contact {
    email: String,
    phone: String,
}

#[test]
fn messages_convention_resolves_labels_and_attributes() {
    let ctx = egui::Context::default();
    let i18n = crate::i18n::I18n::with_format(
        &ctx,
        crate::i18n::locale!("en-US"),
        crate::i18n::AsciiFormat::default(),
        &[tmsg::CATALOG],
    )
    .expect("catalog");
    let c = Contact::default();
    let (email, phone) = (Contact::EMAIL.spec(&c), Contact::PHONE.spec(&c));
    assert_eq!(email.label().text(&i18n), "E-mail");
    let help = |s: &FieldSpec<String>| s.supporting_label().and_then(|l| l.optional(&i18n));
    assert_eq!(help(&email).as_deref(), Some("We never share it"));
    assert_eq!(phone.label().text(&i18n), "Phone");
    assert_eq!(help(&phone), None, "a missing attribute hides the help line");
}

#[derive(Default)]
struct App {
    state: FormState,
    value: Signup,
    press: bool,
    edit_pw: Option<&'static str>,
    show_extra: bool,
    pending: bool,
    submitted: bool,
    first_invalid: Option<FieldPath>,
}

fn show(ui: &mut MineralUi<'_, TestKit>, app: &mut App) {
    let press = std::mem::take(&mut app.press);
    let edit = app.edit_pw.take();
    let show_extra = app.show_extra;
    let mut form = Form::new("f", &mut app.state, &mut app.value).locale(Arc::new(en_us()));
    if app.pending {
        form = form.pending_submit();
    }
    let r = form.show_with(
        ui,
        |f| {
            if let Some(text) = edit {
                f.custom(Signup::PW, |ui, c| {
                    text.clone_into(c.value());
                    c.committed();
                    record(ui, c)
                });
            }
            if !show_extra {
                // Placed elsewhere (another wizard step): `rest` skips it.
                f.mark(Signup::EXTRA);
            }
            f.rest();
        },
        |_, _| press,
    );
    app.submitted |= r.submitted;
    // `Harness::run` runs the repaint pass a submit requests too.
    if r.first_invalid.is_some() {
        app.first_invalid = r.first_invalid;
    }
}

#[test]
fn rest_shows_each_declared_field_once_in_order() {
    let mut h = harness(show, App::default());
    h.state_mut().value.show_extra = true;
    shown();
    h.run();
    let first: Vec<_> = shown().into_iter().take(4).collect();
    assert_eq!(
        first,
        [
            ("f-email".into(), "Email".into(), true),
            ("f-pw".into(), "Pw".into(), true),
            ("f-pw2".into(), "Repeat".into(), false),
            ("f-extra".into(), "Extra".into(), false),
        ]
    );
}

#[test]
fn sync_submit_validates_then_finishes_itself() {
    let mut h = harness(show, App::default());
    h.state_mut().value.value = Signup {
        email: "nope".into(),
        pw2: "xyz".into(),
        ..Signup::valid()
    };
    h.run();
    assert_eq!(
        code(&h.state().value.state, Signup::EMAIL),
        None,
        "errors show after touch or submit"
    );
    h.state_mut().value.press = true;
    h.run();
    let app = &h.state().value;
    assert!(!app.submitted);
    assert_eq!(app.first_invalid, Some(Signup::EMAIL.into()));
    assert_eq!(code(&app.state, Signup::EMAIL).as_deref(), Some("email"));
    assert_eq!(code(&app.state, Signup::PW2).as_deref(), Some("mismatch"));

    h.state_mut().value.value = Signup::valid();
    h.run();
    assert_eq!(
        code(&h.state().value.state, Signup::PW2),
        None,
        "a fixed cross-field error clears"
    );
    h.state_mut().value.edit_pw = Some("abc");
    h.run();
    assert!(h.state().value.state.is_dirty());
    h.state_mut().value.press = true;
    h.run();
    let app = &h.state().value;
    assert!(app.submitted, "valid values submit");
    assert!(
        !app.state.submitting() && !app.state.is_dirty(),
        "a sync submit finishes itself"
    );
}

#[test]
fn pending_submit_stays_in_flight_and_keeps_server_errors() {
    let mut h = harness(show, App::default());
    let app = &mut h.state_mut().value;
    app.value = Signup::valid();
    app.pending = true;
    app.press = true;
    h.run();
    let app = &mut h.state_mut().value;
    assert!(app.submitted && app.state.submitting());
    app.submitted = false;
    app.press = true;
    h.run();
    let app = &mut h.state_mut().value;
    assert!(!app.submitted, "no double submit");
    app.state.finish_submit(Err(vec![
        SubmitError::on_field(Signup::PW, ValidationError::new("taken", "Taken")),
        SubmitError::on_form(ValidationError::new("down", "Server down")),
    ]));
    app.press = true;
    h.run();
    let app = &h.state().value;
    assert!(!app.submitted, "a server error blocks the next submit");
    assert_eq!(code(&app.state, Signup::PW).as_deref(), Some("taken"));
    h.state_mut().value.edit_pw = Some("xyz");
    h.run();
    let app = &h.state().value;
    assert!(
        app.state.field(Signup::PW).is_some_and(|f| f.error().is_none()),
        "an edit answers it"
    );
}

#[test]
fn hidden_invalid_field_reports_and_touches_by_path() {
    let mut h = harness(show, App::default());
    let app = &mut h.state_mut().value;
    app.value = Signup {
        need_extra: true,
        ..Signup::valid()
    };
    app.press = true;
    h.run();
    let app = &mut h.state_mut().value;
    assert!(!app.submitted);
    assert_eq!(app.first_invalid, Some(Signup::EXTRA.into()));
    assert_eq!(
        app.state.form_error().map(|e| e.code.as_ref()),
        Some(i18n::msg::FORM_HIDDEN_ERRORS.id())
    );
    assert!(!app.state.touch(Signup::EXTRA), "the step's field still fails");
    assert!(app.state.touch(Signup::EMAIL));
    app.value.extra = true;
    app.state.request_submit();
    h.run();
    assert!(h.state().value.submitted, "a requested submit runs on the next pass");
}

#[test]
fn rest_descends_into_nested_values_and_list_items() {
    let order = Order {
        main_item: Item { qty: 1 },
        items: vec![Item { qty: 1 }, Item { qty: 0 }],
    };
    let mut h = harness(
        |ui, (state, order): &mut (FormState, Order)| {
            #[expect(
                clippy::redundant_closure_for_method_calls,
                reason = "the method path is not general over the `FormUi` lifetimes"
            )]
            Form::new("o", state, order).show_with(ui, |f| f.rest(), |_, _| false);
        },
        (FormState::default(), order),
    );
    shown();
    h.run();
    let keys: Vec<_> = shown().into_iter().map(|(k, _, _)| k).take(3).collect();
    assert_eq!(keys, ["o-main-item-qty", "o-items-0-qty", "o-items-1-qty"]);
    let state = &h.state().value.0;
    assert!(state.field(Order::ITEMS.at(1).then(Item::QTY)).is_some());
}

#[test]
fn review_regressions() {
    // A click plus a pending request submits once.
    let mut h = harness(show, App::default());
    let app = &mut h.state_mut().value;
    app.value = Signup::valid();
    app.state.request_submit();
    app.press = true;
    h.run();
    h.state_mut().value.submitted = false;
    h.run();
    assert!(!h.state().value.submitted, "the request was consumed by the click pass");

    // A server error on a field not shown keeps the form invalid with the hint; set_error paths touch.
    let app = &mut h.state_mut().value;
    app.state
        .set_error(Signup::EXTRA, Some(ValidationError::new("taken", "Taken")));
    app.press = true;
    h.run();
    let app = &mut h.state_mut().value;
    assert!(!app.submitted);
    assert_eq!(
        app.state.form_error().map(|e| e.code.as_ref()),
        Some(i18n::msg::FORM_HIDDEN_ERRORS.id())
    );
    assert!(!app.state.touch(Signup::EXTRA));
    app.state.set_error(Signup::EXTRA, None);
    h.run();
    assert_eq!(
        h.state().value.state.form_error(),
        None,
        "the hint clears with the hidden error"
    );
    assert!(
        !h.state_mut().value.state.touch(FieldPath::from(Item::QTY)),
        "no match is not a pass"
    );
}

fn plugin_form() -> DynForm {
    DynForm::new([
        DynField::new(
            "name",
            DynCell::text(FieldSpec::new("Name")).required().check(MinLength(3)),
        ),
        DynField::new(
            "level",
            DynCell::number(FieldSpec::new("Level").range(RangeModel::new(1.0, 10.0))).check(NumberRange::at_most(5.0)),
        ),
        DynField::new("tags", DynCell::multi_pick(FieldSpec::new("Tags"))),
        DynField::new("name", DynCell::checkbox(FieldSpec::new("Repeated key"))),
    ])
}

fn set_name(form: &mut DynForm, name: &str) {
    if let Some(DynInput::Text(c)) = form.field_mut("name").map(DynField::input_mut) {
        name.clone_into(c.value_mut());
    }
}

#[test]
fn dynamic_form_validates_its_typed_rules_and_serializes_its_values() {
    let mut form = plugin_form();
    assert_eq!(form.fields().len(), 3, "the repeated key is dropped");
    let report = form.report(&en_us());
    assert_eq!(report.first_invalid(), Some(&FieldPath::named("name")));
    assert!(report.is_required(FieldPath::named("name")));
    set_name(&mut form, "ab");
    let report = form.report(&en_us());
    assert_eq!(
        report.error(FieldPath::named("name")).map(|e| e.code.as_ref()),
        Some("mineral-min-length")
    );
    set_name(&mut form, "abc");
    assert!(
        form.report(&en_us()).is_valid(),
        "the level starts at its range minimum"
    );
    if let Some(DynInput::Number(c)) = form.field_mut("level").map(DynField::input_mut) {
        *c.value_mut() = 9.0;
    }
    assert_eq!(form.report(&en_us()).first_invalid(), Some(&FieldPath::named("level")));
    assert_eq!(
        serde_json::to_value(&form).ok(),
        Some(serde_json::json!({ "name": "abc", "level": 9.0, "tags": [] }))
    );
}

#[test]
fn dynamic_form_renders_through_the_kit_and_submits() {
    let mut h = harness(
        |ui, (state, form, submitted, press): &mut (FormState, DynForm, bool, bool)| {
            let press = std::mem::take(press);
            #[expect(
                clippy::redundant_closure_for_method_calls,
                reason = "the method path is not general over the `FormUi` lifetimes"
            )]
            let r = Form::new("p", state, form).show_with(ui, |f| f.rest(), |_, _| press);
            *submitted |= r.submitted;
        },
        (FormState::default(), plugin_form(), false, true),
    );
    shown();
    h.run();
    let fields = shown();
    let keys: Vec<_> = fields
        .iter()
        .map(|(k, l, r)| (k.as_str(), l.as_str(), *r))
        .take(3)
        .collect();
    assert_eq!(
        keys,
        [
            ("p-name", "Name", true),
            ("p-level", "Level", false),
            ("p-tags", "Tags", false)
        ]
    );
    assert!(!h.state().value.2, "the blank required name blocks");
    let state = &h.state().value.0;
    assert!(
        state
            .field(FieldPath::named("name"))
            .and_then(FieldState::error)
            .is_some()
    );
    let app = &mut h.state_mut().value;
    set_name(&mut app.1, "Ann");
    app.3 = true;
    h.run();
    assert!(h.state().value.2);
}

#[test]
fn dynamic_form_lists_the_kinds_a_kit_does_not_render() {
    struct TextOnly;

    impl FieldWidget<kind::Text, String> for TextOnly {
        fn show(ui: &mut MineralUi<'_, Self>, _: &mut FieldCtx<'_, String, kind::Text>) -> egui::Response {
            ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
        }
    }

    impl DynWidgets for TextOnly {
        const WIDGETS: DynTable<Self> = DynTable {
            text: Some(FieldWidget::show),
            ..DynTable::NONE
        };
    }

    let form = plugin_form();
    let missing: Vec<_> = form.unsupported::<TextOnly>().map(DynField::key).collect();
    assert_eq!(missing, ["level", "tags"]);
    assert_eq!(form.unsupported::<TestKit>().count(), 0);
}

impl FormKit for TestKit {
    fn section(ui: &mut MineralUi<'_, Self>, _: crate::semantic::StableId, title: &str) -> egui::Response {
        SHOWN.with_borrow_mut(|s| s.push(("section".into(), title.to_owned(), false)));
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
    }
}

#[derive(Default, Form)]
struct Probe {
    detector: bool,
    #[form(section = "Detection", show_if = Self::is_detector, required)]
    threshold: String,
    #[form(enabled_if = Self::is_detector, check = MinLength(2))]
    note: String,
    #[form(kind = Number, step = 0.5, decimals = 2, suffix = "mm", commit_on_submit)]
    size: Option<f64>,
}

impl Probe {
    fn is_detector(&self) -> bool {
        self.detector
    }
}

#[test]
fn conditions_gate_fields_and_their_rules() {
    let mut p = Probe {
        note: "x".into(),
        ..Probe::default()
    };
    assert!(
        p.report(&en_us()).is_valid(),
        "hidden and disabled fields skip their rules"
    );
    assert!(Probe::NOTE.spec(&p).is_disabled());
    p.detector = true;
    let r = p.report(&en_us());
    assert!(r.error(Probe::THRESHOLD).is_some() && r.error(Probe::NOTE).is_some());
    assert!(!Probe::NOTE.spec(&p).is_disabled());

    let size = Probe::SIZE.spec(&p);
    assert!(size.commits_on_submit());
    assert_eq!(size.options().suffix, Some(Label::from("mm")));
    let range = size.options().range_for::<f64>();
    assert_eq!((range.step_size(), range.fraction_digit_count()), (Some(0.5), Some(2)));
}

#[derive(Default)]
struct Live {
    state: FormState,
    value: Probe,
    query: Option<&'static str>,
    mixed: Vec<FieldPath>,
    type_note: Option<&'static str>,
    edits: Vec<FieldPath>,
    saw_mixed: Vec<bool>,
}

fn live_fields(f: &mut FormUi<'_, '_, '_, TestKit, Probe>, saw: &mut Vec<bool>, typed: Option<&str>) {
    f.custom(Probe::NOTE, |ui, c| {
        saw.push(c.mixed());
        let ((), changed) = c.with_value(String::new, |v| {
            if let Some(t) = typed {
                v.push_str(t);
            }
            ((), typed.is_some())
        });
        if changed {
            c.changed();
        }
        record(ui, c)
    });
    f.rest();
}

fn live(ui: &mut MineralUi<'_, TestKit>, app: &mut Live) {
    let typed = app.type_note.take();
    let query = app.query;
    let mut saw = Vec::new();
    let r = Form::new("f", &mut app.state, &mut app.value)
        .mixed(&app.mixed)
        .submit_control(false)
        .show_with(
            ui,
            |f| match query {
                Some(q) => f.filtered(&mut |label| label.contains(q), |f| live_fields(f, &mut saw, typed)),
                None => live_fields(f, &mut saw, typed),
            },
            |_, footer| {
                assert!(!footer.submit, "the footer is told to leave out the submit control");
                false
            },
        );
    app.edits = r.edits;
    app.saw_mixed = saw;
}

#[test]
fn live_form_reports_edits_mixed_values_and_filters_labels() {
    let mut h = harness(live, Live::default());
    shown();
    h.run();
    let labels: Vec<_> = shown().into_iter().map(|(_, l, _)| l).collect();
    assert_eq!(
        labels,
        ["Note", "Detector", "Detection", "Size"],
        "show_if hides the threshold; its section still heads the fields after it"
    );
    assert_eq!(h.state().value.edits, []);

    let app = &mut h.state_mut().value;
    app.value.detector = true;
    app.value.note = "kept".into();
    app.mixed = vec![Probe::NOTE.into()];
    app.type_note = Some("ab");
    h.run();
    let app = &h.state().value;
    assert_eq!(app.saw_mixed.first(), Some(&true));
    assert_eq!(
        app.value.note, "ab",
        "an edit of a mixed field replaces the values it stood for"
    );
    assert_eq!(app.edits, [FieldPath::from(Probe::NOTE)]);
    let labels: Vec<_> = shown().into_iter().map(|(_, l, _)| l).collect();
    assert!(labels.contains(&"Detection".to_owned()) && labels.contains(&"Threshold".to_owned()));

    h.state_mut().value.query = Some("Size");
    h.run();
    let labels: Vec<_> = shown().into_iter().map(|(_, l, _)| l).collect();
    assert!(
        labels.ends_with(&["Size".to_owned()]) && !labels.contains(&"Detection".to_owned()),
        "a filter shows matching fields only and no headings: {labels:?}"
    );
}

// An app derive's output: keys from `FieldKey::new`, rules and placement by hand.
struct Manual {
    name: String,
}

impl Manual {
    const NAME: FieldKey<Self, String> =
        FieldKey::new("name", 0, |m| &m.name, |m| &mut m.name, |_| FieldSpec::new("Name"));
}

impl FormModel for Manual {
    fn validate(&self, v: &mut Validation<'_, Self>) {
        v.field(Self::NAME).required();
    }
}

impl<K: FieldWidget<kind::Text, String>> FormFields<K> for Manual {
    fn field_count(&self) -> usize {
        1
    }

    fn show_index(f: &mut FormUi<'_, '_, '_, K, Self>, index: usize) {
        if index == 0 {
            f.show(Self::NAME);
        }
    }
}

#[test]
fn hand_written_impls_drive_a_form() {
    let r = Manual { name: String::new() }.report(&en_us());
    assert_eq!(r.first_invalid(), Some(&Manual::NAME.into()));
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Manual)| {
            #[expect(
                clippy::redundant_closure_for_method_calls,
                reason = "the method path is not general over the `FormUi` lifetimes"
            )]
            let _: FormResponse = Form::new("m", state, value).show_with(ui, |f| f.rest(), |_, _| false);
        },
        (FormState::default(), Manual { name: "a".into() }),
    );
    shown();
    h.run();
    assert_eq!(shown(), [("m-name".to_owned(), "Name".to_owned(), true)]);
}

#[test]
fn filtered_out_errors_count_as_hidden_and_enter_needs_a_submit_control() {
    let mut h = harness(
        |ui, (state, value, press, control): &mut (FormState, Signup, bool, bool)| {
            let press = std::mem::take(press);
            let _: FormResponse = Form::new("f", state, value)
                .locale(Arc::new(en_us()))
                .submit_control(*control)
                .show_with(
                    ui,
                    |f| {
                        #[expect(
                            clippy::redundant_closure_for_method_calls,
                            reason = "the method path is not general over the `FormUi` lifetimes"
                        )]
                        f.filtered(&mut |label| label == "Repeat", |f| f.rest());
                        f.custom(Signup::EXTRA, |ui, c| {
                            if press {
                                c.submit();
                            }
                            record(ui, c)
                        });
                    },
                    |_, _| false,
                );
        },
        (FormState::default(), Signup::default(), true, false),
    );
    h.run();
    assert_eq!(
        h.state().value.0.submit_count(),
        0,
        "Enter does not submit without a submit control"
    );
    let app = &mut h.state_mut().value;
    (app.2, app.3) = (true, true);
    h.run();
    let state = &h.state().value.0;
    assert_eq!(state.submit_count(), 1);
    assert_eq!(
        state.form_error().map(|e| e.code.as_ref()),
        Some(i18n::msg::FORM_HIDDEN_ERRORS.id()),
        "the filtered-out invalid email counts as hidden"
    );
}
