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

fn record<V: FieldValue, Kd: FieldKind<V>>(
    ui: &mut MineralUi<'_, TestKit>,
    f: &mut FieldCtx<'_, V, Kd>,
) -> egui::Response {
    SHOWN.with_borrow_mut(|s| s.push((f.salt().key().to_owned(), f.label().to_owned(), f.required())));
    ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
}

impl<V: FieldValue, Kd: FieldKind<V>> FieldWidget<Kd, V> for TestKit {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, V, Kd>, (): &()) -> egui::Response {
        record(ui, f)
    }
}

impl DynWidgets for TestKit {
    const WIDGETS: DynTable<Self> = DynTable {
        text: Some(super::show_field),
        check: Some(super::show_field),
        switch: Some(super::show_field),
        number: Some(super::show_field),
        slider: Some(super::show_field),
        date: Some(super::show_field),
        pick: Some(super::show_field),
        multi_pick: Some(super::show_field),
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
            v.error(Self::KEYS.pw2, ValidationError::new("mismatch", "Passwords differ"));
        }
        if self.need_extra {
            v.field(Self::KEYS.extra).required();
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

fn code(state: &FormState, path: impl Into<FieldId>) -> Option<String> {
    state.field(path)?.error().map(|e| e.code.to_string())
}

#[test]
fn derive_declares_keys_rules_and_presentation() {
    assert_eq!((Signup::KEYS.email.name(), Signup::KEYS.extra.index()), ("email", 3));
    let r = Signup::default().report(&en_us());
    assert_eq!(r.first_invalid(), Some(&Signup::KEYS.email.into()));
    assert!(r.is_required(Signup::KEYS.email) && r.is_required(Signup::KEYS.pw) && !r.is_required(Signup::KEYS.pw2));
    assert_eq!(
        r.error(Signup::KEYS.email).map(|e| e.code.as_ref()),
        Some("mineral-required")
    );
    assert!(Signup::valid().report(&en_us()).is_valid());

    let s = Signup::default();
    let pw = Signup::KEYS.pw.spec(&s, &());
    assert_eq!(
        pw.label(),
        &Label::from("Pw"),
        "labels default to the humanized field name"
    );
    assert!(pw.options().masked);
    assert_eq!(pw.validates_on(), ValidateOn::Change);
    assert_eq!(Signup::KEYS.email.spec(&s, &()).label(), &Label::from("Email"));
    let _: FieldKey<Signup, bool, kind::Switch> = Signup::KEYS.extra;
    let _: FieldKey<Signup, Option<crate::date::Date>, kind::Date> = Signup::KEYS.start;
    let _: FieldKey<Signup, String, kind::Text> = Signup::KEYS.email;
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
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
    assert_eq!(*first, Order::KEYS.main_item.then(Item::KEYS.qty));
    assert_eq!(first.salt().key(), "main-item-qty");
    assert!(first.starts_with(&Order::KEYS.main_item.into()));
    assert!(r.error(Order::KEYS.items.at(1).then(Item::KEYS.qty)).is_some());
    assert!(r.error(Order::KEYS.items.at(0).then(Item::KEYS.qty)).is_none());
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
    let i18n = crate::i18n::I18n::with_format(
        crate::i18n::locale!("en-US"),
        crate::i18n::AsciiFormat::default(),
        &[tmsg::CATALOG],
    )
    .expect("catalog");
    let c = Contact::default();
    let (email, phone) = (Contact::KEYS.email.spec(&c, &()), Contact::KEYS.phone.spec(&c, &()));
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
    if press {
        app.state.request_submit();
    }
    let mut form = Form::new("f", &mut app.value)
        .state(&mut app.state)
        .locale(Arc::new(en_us()));
    if app.pending {
        form = form.pending_submit();
    }
    let r = form.show_with(ui, |f| {
        if let Some(text) = edit {
            f.custom(Signup::KEYS.pw, |ui, c| {
                c.edit_or_blank(String::new, |v| {
                    text.clone_into(v);
                    ((), Interaction::commit())
                });
                record(ui, c)
            });
        }
        if !show_extra {
            // Placed elsewhere (another wizard step): `rest` skips it.
            f.mark(Signup::KEYS.extra);
        }
        f.rest();
    });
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
        code(&h.state().value.state, Signup::KEYS.email),
        None,
        "errors show after touch or submit"
    );
    h.state_mut().value.press = true;
    h.run();
    let app = &h.state().value;
    assert!(!app.submitted);
    assert_eq!(app.first_invalid, Some(Signup::KEYS.email.into()));
    assert_eq!(code(&app.state, Signup::KEYS.email).as_deref(), Some("email"));
    assert_eq!(code(&app.state, Signup::KEYS.pw2).as_deref(), Some("mismatch"));

    h.state_mut().value.value = Signup::valid();
    h.run();
    assert_eq!(
        code(&h.state().value.state, Signup::KEYS.pw2),
        None,
        "a fixed cross-field error clears"
    );
    // Typing the value it already holds is no edit.
    h.state_mut().value.edit_pw = Some("abc");
    h.run();
    assert!(!h.state().value.state.is_dirty());
    h.state_mut().value.value.pw = "xyz".into();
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
        SubmitError::on_field(Signup::KEYS.pw, ValidationError::new("taken", "Taken")),
        SubmitError::on_form(ValidationError::new("down", "Server down")),
    ]));
    app.press = true;
    h.run();
    let app = &h.state().value;
    assert!(!app.submitted, "a server error blocks the next submit");
    assert_eq!(code(&app.state, Signup::KEYS.pw).as_deref(), Some("taken"));
    h.state_mut().value.edit_pw = Some("xyz");
    h.run();
    let app = &h.state().value;
    assert!(
        app.state.field(Signup::KEYS.pw).is_some_and(|f| f.error().is_none()),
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
    assert_eq!(app.first_invalid, Some(Signup::KEYS.extra.into()));
    assert_eq!(
        app.state.form_error().map(|e| e.code.as_ref()),
        Some("mineral-form-hidden-errors")
    );
    assert!(!app.state.touch(Signup::KEYS.extra), "the step's field still fails");
    assert!(app.state.touch(Signup::KEYS.email));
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
            Form::new("o", order).state(state).show_with(ui, |f| f.rest());
        },
        (FormState::default(), order),
    );
    shown();
    h.run();
    let keys: Vec<_> = shown().into_iter().map(|(k, _, _)| k).take(3).collect();
    assert_eq!(keys, ["o-main-item-qty", "o-items-0-qty", "o-items-1-qty"]);
    let state = &h.state().value.0;
    assert!(state.field(Order::KEYS.items.at(1).then(Item::KEYS.qty)).is_some());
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
        .set_error(Signup::KEYS.extra, Some(ValidationError::new("taken", "Taken")));
    app.press = true;
    h.run();
    let app = &mut h.state_mut().value;
    assert!(!app.submitted);
    assert_eq!(
        app.state.form_error().map(|e| e.code.as_ref()),
        Some("mineral-form-hidden-errors")
    );
    assert!(!app.state.touch(Signup::KEYS.extra));
    app.state.set_error(Signup::KEYS.extra, None);
    h.run();
    assert_eq!(
        h.state().value.state.form_error(),
        None,
        "the hint clears with the hidden error"
    );
    assert!(
        !h.state_mut().value.state.touch(FieldPath::from(Item::KEYS.qty)),
        "no match is not a pass"
    );
}

fn plugin_form() -> DynSchema {
    DynSchema::new([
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

fn set_name(values: &mut DynValues, name: &str) {
    values.set("name", DynValue::Text(name.into()));
}

#[test]
fn dynamic_form_validates_its_typed_rules_and_serializes_its_values() {
    let schema = plugin_form();
    assert_eq!(schema.fields().len(), 3, "the repeated key is dropped");
    let mut values = schema.values();
    let report = |values: &mut DynValues| DynForm::new(&schema, values).report(&en_us());
    let r = report(&mut values);
    assert_eq!(r.first_invalid(), Some(&FieldPath::named("name")));
    assert!(r.is_required(FieldPath::named("name")));
    set_name(&mut values, "ab");
    assert_eq!(
        report(&mut values)
            .error(FieldPath::named("name"))
            .map(|e| e.code.as_ref()),
        Some("mineral-min-length")
    );
    set_name(&mut values, "abc");
    assert!(report(&mut values).is_valid(), "the level starts at its range minimum");
    values.set("level", DynValue::Number(9.0));
    assert_eq!(report(&mut values).first_invalid(), Some(&FieldPath::named("level")));
    values.set("level", DynValue::Text("not a number".into()));
    assert!(
        report(&mut values).error(FieldPath::named("level")).is_none(),
        "a mismatched value resets"
    );
    assert_eq!(values.get("level"), Some(&DynValue::Number(1.0)));
    assert_eq!(
        serde_json::to_value(&values).ok(),
        Some(serde_json::json!({ "name": "abc", "level": 1.0, "tags": [] }))
    );
}

#[test]
fn dynamic_form_renders_through_the_kit_and_submits() {
    let mut h = harness(
        |ui, (state, values, submitted, press, edits): &mut (FormState, DynValues, bool, bool, Vec<DynEdit>)| {
            if std::mem::take(press) {
                state.request_submit();
            }
            let schema = plugin_form();
            let mut form = DynForm::new(&schema, values);
            #[expect(
                clippy::redundant_closure_for_method_calls,
                reason = "the method path is not general over the `FormUi` lifetimes"
            )]
            let r = Form::new("p", &mut form).state(state).show_with(ui, |f| f.rest());
            *submitted |= r.submitted;
            edits.extend(r.edits);
        },
        (FormState::default(), DynValues::default(), false, true, Vec::new()),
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
    assert_eq!(h.state().value.1.get("name"), Some(&DynValue::Text("Ann".into())));
}

#[test]
fn dynamic_form_lists_the_kinds_a_kit_does_not_render() {
    struct TextOnly;

    impl FieldWidget<kind::Text, String> for TextOnly {
        type Props = ();

        fn show(ui: &mut MineralUi<'_, Self>, _: &mut FieldCtx<'_, String, kind::Text>, (): &()) -> egui::Response {
            ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
        }
    }

    impl DynWidgets for TextOnly {
        const WIDGETS: DynTable<Self> = DynTable {
            text: Some(super::show_field),
            ..DynTable::NONE
        };
    }

    let form = plugin_form();
    let missing: Vec<_> = form.unsupported::<TextOnly>().map(DynField::key).collect();
    assert_eq!(missing, ["level", "tags"]);
    assert_eq!(form.unsupported::<TestKit>().count(), 0);
}

thread_local! {
    // Text TestKit drew and whether its `Ui` was enabled.
    pub(super) static TEXTS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

impl FormKit for TestKit {
    fn section(ui: &mut MineralUi<'_, Self>, _: crate::semantic::StableId, title: &str) -> egui::Response {
        SHOWN.with_borrow_mut(|s| s.push(("section".into(), title.to_owned(), false)));
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
    }

    fn form_error(ui: &mut MineralUi<'_, Self>, _: &KeyedSalt, _: &str) -> egui::Response {
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
    }

    fn drop_indicator(_: &mut MineralUi<'_, Self>, _: egui::Rangef, _: f32) {}

    fn spacing(ui: &MineralUi<'_, Self>) -> super::FormSpacing {
        super::FormSpacing::from_style(ui.spacing()).with_min_row_height(KIT_MIN_ROW.get())
    }

    // No fonts in the test context: 6x10 per char, one line.
    fn text(ui: &mut MineralUi<'_, Self>, text: &str, role: TextRole) -> egui::Response {
        TEXTS.with_borrow_mut(|t| t.push((text.to_owned(), ui.is_enabled())));
        let size = Self::text_size(ui, text, role, f32::INFINITY);
        ui.allocate_response(size, egui::Sense::hover())
    }

    #[expect(clippy::cast_precision_loss, reason = "test labels are short")]
    fn text_size(_: &MineralUi<'_, Self>, text: &str, _: TextRole, _: f32) -> egui::Vec2 {
        if text.is_empty() {
            egui::Vec2::ZERO
        } else {
            egui::vec2(6.0 * text.chars().count() as f32, 10.0)
        }
    }
}

impl FormKitControls for TestKit {
    fn submit(ui: &mut MineralUi<'_, Self>, _: &SubmitControl<'_>) -> egui::Response {
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::click())
    }

    fn divider(ui: &mut MineralUi<'_, Self>) -> egui::Response {
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
    }

    // A painted glyph, not a font icon.
    type Glyph = char;

    fn list_control(ui: &mut MineralUi<'_, Self>, salt: KeyedSalt, control: ListControl<'_, char>) -> egui::Response {
        CONTROLS.with_borrow_mut(|c| {
            c.push(Drawn {
                key: salt.key().to_owned(),
                label: control.label.to_owned(),
                tooltip: control.tooltip.map(str::to_owned),
                glyph: control.glyph,
                enabled: control.enabled,
            });
        });
        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::click())
    }
}

// A list control the kit drew.
#[derive(Clone, Debug)]
struct Drawn {
    key: String,
    label: String,
    tooltip: Option<String>,
    glyph: Option<char>,
    enabled: bool,
}

thread_local! {
    static CONTROLS: RefCell<Vec<Drawn>> = const { RefCell::new(Vec::new()) };
}

#[test]
fn list_controls_take_list_looks_and_grey_out_edge_moves() {
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Order)| {
            Form::new("o", value).state(state).show_with(ui, |f| {
                let controls = ListControls::new()
                    .reorder(true)
                    .label(ListAction::MoveUp, "Raise")
                    .tooltip(ListAction::Add, "Adds an item")
                    .glyph(ListAction::MoveDown, 'v')
                    .append_with("More", || Item { qty: 0 });
                f.list_with(Order::KEYS.items, controls, |f, _| f.rest());
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: vec![Item { qty: 1 }, Item { qty: 2 }],
            },
        ),
    );
    CONTROLS.with_borrow_mut(Vec::clear);
    h.run();
    let drawn = CONTROLS.with_borrow(Clone::clone);
    let find = |key: &str| drawn.iter().rev().find(|c| c.key == key).cloned();
    let Some(up) = find("o-items-0-move-up") else {
        panic!("{drawn:?}")
    };
    assert_eq!(
        (up.label.as_str(), up.enabled),
        ("Raise", false),
        "label override, greyed at the top"
    );
    let Some(down) = find("o-items-0-move-down") else {
        panic!("{drawn:?}")
    };
    assert_eq!(
        (down.label.as_str(), down.glyph, down.tooltip, down.enabled),
        ("Move down", Some('v'), None, true),
        "core label, the kit's glyph type"
    );
    assert_eq!(find("o-items-1-move-down").map(|c| c.enabled), Some(false));
    let Some(add) = find("o-items-add") else {
        panic!("{drawn:?}")
    };
    assert_eq!(
        (add.label.as_str(), add.tooltip.as_deref()),
        ("More", Some("Adds an item"))
    );
}

#[derive(Default, Form)]
struct Probe {
    detector: bool,
    #[form(show_if = self.is_detector(), required)]
    threshold: String,
    #[form(enabled_if = self.is_detector(), check = MinLength(2))]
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
    assert!(Probe::KEYS.note.spec(&p, &()).is_disabled());
    p.detector = true;
    let r = p.report(&en_us());
    assert!(r.error(Probe::KEYS.threshold).is_some() && r.error(Probe::KEYS.note).is_some());
    assert!(!Probe::KEYS.note.spec(&p, &()).is_disabled());

    let size = Probe::KEYS.size.spec(&p, &());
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
    edits: Vec<FormEdit>,
    saw_mixed: Vec<bool>,
}

fn live_fields(f: &mut FormUi<'_, '_, TestKit, Probe>, saw: &mut Vec<bool>, typed: Option<&str>) {
    f.custom(Probe::KEYS.note, |ui, c| {
        saw.push(c.mixed());
        c.edit_or_blank(String::new, |v| {
            if let Some(t) = typed {
                v.push_str(t);
            }
            ((), Interaction::typing())
        });
        record(ui, c)
    });
    f.show(Probe::KEYS.detector);
    f.section("detection", "Detection");
    f.rest();
}

fn live(ui: &mut MineralUi<'_, TestKit>, app: &mut Live) {
    let typed = app.type_note.take();
    let query = app.query;
    let mut saw = Vec::new();
    let r = Form::new("f", &mut app.value)
        .state(&mut app.state)
        .mixed(&app.mixed)
        .submit_control(false)
        .show_with(ui, |f| {
            match query {
                Some(q) => f.filtered(&mut |label| label.contains(q), |f| live_fields(f, &mut saw, typed)),
                None => live_fields(f, &mut saw, typed),
            }
            assert!(f.submit().is_none(), "no submit control under submit_control(false)");
        });
    app.edits = r.paths;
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
        "show_if hides the threshold; the section still heads the fields after it"
    );
    assert_eq!(h.state().value.edits, []);

    let app = &mut h.state_mut().value;
    app.value.detector = true;
    app.value.note = "kept".into();
    app.mixed = vec![Probe::KEYS.note.into()];
    app.type_note = Some("ab");
    h.run();
    let app = &h.state().value;
    assert_eq!(app.saw_mixed.first(), Some(&true));
    assert_eq!(
        app.value.note, "ab",
        "an edit of a mixed field replaces the values it stood for"
    );
    assert_eq!(app.edits, [FormEdit::Field(Probe::KEYS.note.into())]);
    let labels: Vec<_> = shown().into_iter().map(|(_, l, _)| l).collect();
    assert!(labels.contains(&"Detection".to_owned()) && labels.contains(&"Threshold".to_owned()));

    h.state_mut().value.query = Some("Size");
    h.run();
    let labels: Vec<_> = shown().into_iter().map(|(_, l, _)| l).collect();
    assert_eq!(
        labels,
        ["Detection", "Size"],
        "a filter shows matching fields under the heading of their section"
    );
}

// An app derive's output: keys from `FieldKey::new`, rules and placement by hand.
struct Manual {
    name: String,
}

impl Manual {
    const NAME: FieldKey<Self, String> = FieldKey::new("name", 0, |m: &Self| &m.name, |m| &mut m.name)
        .spec_with(|_| FieldSpec::new("Name"))
        .with_edit(ManualEdit::Name);
}

#[derive(Clone, Debug, PartialEq)]
enum ManualEdit {
    Name(String),
}

impl FormModel for Manual {
    type Context = ();
    type Edit = ManualEdit;

    fn apply(&mut self, ManualEdit::Name(name): ManualEdit) -> Option<ManualEdit> {
        Some(ManualEdit::Name(std::mem::replace(&mut self.name, name)))
    }

    fn edit_path_under(&self, ManualEdit::Name(_): &ManualEdit, prefix: Option<&FieldPath>) -> FieldPath {
        FieldPath::under(prefix, "name")
    }

    fn validate(&self, v: &mut Validation<'_, Self>) {
        v.field(Self::NAME).required();
    }
}

impl<V: VisitField<Self, String, kind::Text>> VisitFields<V> for Manual {
    const FIELD_COUNT: usize = 1;

    fn visit_index(visitor: &mut V, index: usize) {
        if index == 0 {
            visitor.visit_field(Self::NAME);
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
            let _: FormResponse<Manual> = Form::new("m", value).state(state).show_with(ui, |f| f.rest());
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
            let _: FormResponse<Signup> = Form::new("f", value)
                .state(state)
                .locale(Arc::new(en_us()))
                .submit_control(*control)
                .show_with(ui, |f| {
                    #[expect(
                        clippy::redundant_closure_for_method_calls,
                        reason = "the method path is not general over the `FormUi` lifetimes"
                    )]
                    f.filtered(&mut |label| label == "Repeat", |f| f.rest());
                    f.custom(Signup::KEYS.extra, |ui, c| {
                        c.edit_or_blank(|| false, |_| ((), Interaction::typing().submit(press)));
                        record(ui, c)
                    });
                    f.submit();
                });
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
        Some("mineral-form-hidden-errors"),
        "the filtered-out invalid email counts as hidden"
    );
}

#[derive(Default, Form)]
struct Roster {
    #[form(list, key = Member::id)]
    members: Vec<Member>,
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Member {
    #[form(skip)]
    id: u32,
    name: String,
}

impl Member {
    fn id(&self) -> u32 {
        self.id
    }
}

#[derive(Default)]
struct Team {
    state: FormState,
    value: Roster,
    // (index, target) of a move, index of a removal, an insert.
    move_to: Option<(usize, usize)>,
    remove: Option<usize>,
    add: bool,
    edits: Vec<FormEdit>,
}

fn team(ui: &mut MineralUi<'_, TestKit>, app: &mut Team) {
    let (move_to, remove, add) = (app.move_to.take(), app.remove.take(), std::mem::take(&mut app.add));
    let r = Form::new("r", &mut app.value).state(&mut app.state).show_with(ui, |f| {
        f.list(Roster::KEYS.members, |f, item| {
            f.rest();
            match (move_to, remove) {
                (Some((from, to)), _) if from == item.index() => item.move_to(to),
                (_, Some(i)) if i == item.index() => item.remove(),
                _ => {}
            }
        });
        if add {
            f.insert(
                Roster::KEYS.members,
                usize::MAX,
                Member {
                    id: 9,
                    name: "new".into(),
                },
            );
        }
    });
    app.edits = r.paths;
}

fn member(id: u32) -> Member {
    Member {
        id,
        name: format!("m{id}"),
    }
}

#[test]
fn keyed_list_items_keep_their_state_and_report_list_edits() {
    let mut h = harness(team, Team::default());
    h.state_mut().value.value.members = vec![member(1), member(2), member(3)];
    shown();
    h.run();
    let keys: Vec<_> = shown().into_iter().map(|(k, _, _)| k).collect();
    assert_eq!(
        keys,
        ["r-members-0-name", "r-members-1-name", "r-members-2-name"],
        "agent keys keep the index"
    );

    let list = Roster::KEYS.members;
    let first = list.item(0, &member(1)).then(Member::KEYS.name);
    h.state_mut()
        .value
        .state
        .set_error(first.clone(), Some(ValidationError::new("taken", "Taken")));
    h.state_mut().value.move_to = Some((0, 2));
    h.run();
    let app = &h.state().value;
    let ids: Vec<_> = app.value.members.iter().map(|m| m.id).collect();
    assert_eq!(ids, [2, 3, 1]);
    assert_eq!(
        app.edits,
        [FormEdit::Moved {
            list: list.into(),
            from: 0,
            to: 2
        }]
    );
    assert_eq!(
        list.item(2, &member(1)).then(Member::KEYS.name),
        first,
        "a keyed item's path follows the item"
    );
    assert!(
        app.state.field(first).and_then(FieldState::error).is_some(),
        "its error moved with it"
    );

    h.state_mut().value.remove = Some(0);
    h.state_mut().value.add = true;
    h.run();
    let app = &h.state().value;
    let ids: Vec<_> = app.value.members.iter().map(|m| m.id).collect();
    assert_eq!(ids, [3, 1, 9]);
    assert_eq!(
        app.edits,
        [
            FormEdit::Removed {
                list: list.into(),
                index: 0
            },
            FormEdit::Inserted {
                list: list.into(),
                index: 2
            },
        ]
    );
    assert!(
        app.state.field(list).is_some_and(FieldState::dirty),
        "list edits dirty the list"
    );
}

#[derive(Default)]
struct Widths {
    state: FormState,
    value: Signup,
    // Widths the email and password widgets got, and the row's.
    got: (f32, f32, f32),
}

fn widths(ui: &mut MineralUi<'_, TestKit>, app: &mut Widths) {
    let got = &mut app.got;
    let _: FormResponse<Signup> = Form::new("w", &mut app.value).state(&mut app.state).show_with(ui, |f| {
        got.2 = f.ui().available_width();
        f.within(Row::new("row").gap(10.0), |f| {
            f.cell(Cell::new().width(50.0)).custom(Signup::KEYS.email, |ui, _| {
                got.0 = ui.available_width();
                ui.allocate_response(egui::vec2(50.0, 20.0), egui::Sense::hover())
            });
            f.cell(Cell::new().stretch(1.0)).custom(Signup::KEYS.pw, |ui, _| {
                got.1 = ui.available_width();
                ui.allocate_response(egui::vec2(got.1, 20.0), egui::Sense::hover())
            });
        });
    });
}

#[test]
fn row_gives_stretched_children_the_width_left() {
    let mut h = harness(widths, Widths::default());
    h.run();
    let (fixed, stretched, total) = h.state().value.got;
    assert!((fixed - 50.0).abs() < 0.5, "a fixed cell keeps its width: {fixed}");
    assert!(
        (stretched - (total - 50.0 - 10.0)).abs() < 1.0,
        "the stretched cell takes the rest after the gap: {stretched} of {total}"
    );
}

#[derive(Default, Form)]
struct Lens {
    flipped: bool,
    focal: String,
}

#[derive(Default, Form)]
struct Shape {
    width: String,
}

#[derive(Default, Form)]
enum PartKind {
    Lens(Lens),
    Rectangle(Shape),
    Ellipse(Shape),
    #[default]
    Mirror,
}

#[derive(Default, Form)]
struct Part {
    name: String,
    #[form(nested)]
    kind: PartKind,
    note: String,
    extra: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Named,
}

crate::__view! {
    kit = TestKit;
    core = crate;

    fn lens_form(bind l: Lens, tag: &str) {
        l.focal,
    }

    fn part_form(bind p: Part, tag: &str) -> Act {
        p.name
        let named = !p.name.is_empty();
        match p.kind {
            PartKind::Lens(l) if l.flipped => { lens_form(l, tag) l.flipped }
            PartKind::Lens(l) => lens_form(l, tag),
            PartKind::Rectangle(s) | PartKind::Ellipse(s) => s.width,
            _ => {},
        }
        if named { p.name }
        {
            if f.value().name == "emit" {
                actions.push(Act::Named);
            }
        }
        ..p
    }
}

fn parts(ui: &mut MineralUi<'_, TestKit>, app: &mut (FormState, Part, Option<Act>)) {
    let (state, value, act) = app;
    let r = Form::new("p", value).state(state).show_with(ui, |f| part_form(f, "t"));
    *act = r.inner.first().copied();
}

fn keys() -> Vec<String> {
    shown().into_iter().map(|(k, _, _)| k).collect()
}

#[test]
fn view_passes_rust_through_and_matches_variants_with_guards_and_or_patterns() {
    let mut h = harness(parts, (FormState::default(), Part::default(), None));
    shown();
    h.run();
    assert_eq!(
        keys(),
        ["p-name", "p-note", "p-extra"],
        "a unit arm places nothing, `..p` the unplaced fields"
    );
    h.state_mut().value.1.kind = PartKind::Lens(Lens::default());
    h.run();
    assert_eq!(keys(), ["p-name", "p-kind-lens-focal", "p-note", "p-extra"]);
    h.state_mut().value.1.kind = PartKind::Lens(Lens {
        flipped: true,
        ..Lens::default()
    });
    h.run();
    assert_eq!(
        keys(),
        [
            "p-name",
            "p-kind-lens-focal",
            "p-kind-lens-flipped",
            "p-note",
            "p-extra"
        ],
        "the guard picks the arm"
    );
    h.state_mut().value.1.kind = PartKind::Rectangle(Shape::default());
    h.run();
    assert_eq!(keys(), ["p-name", "p-kind-rectangle-width", "p-note", "p-extra"]);
    h.state_mut().value.1.kind = PartKind::Ellipse(Shape::default());
    h.state_mut().value.1.name = "emit".into();
    h.run();
    assert_eq!(
        keys(),
        ["p-name", "p-kind-ellipse-width", "p-name-1", "p-note", "p-extra"],
        "a second placement gets its own salt"
    );
    assert_eq!(h.state().value.2, Some(Act::Named), "a Rust block pushes to `actions`");
}

// Forms that apply each edit at once need no `FormKitControls`.
fn settings<K: FormKit>(f: &mut FormUi<'_, '_, K, Probe>) {
    f.section("general", "General");
    f.form_error();
}

#[test]
fn a_kit_without_controls_places_sections_and_errors() {
    let mut h = harness(
        |ui, state: &mut (FormState, Probe)| {
            let (state, value) = state;
            Form::new("s", value)
                .state(state)
                .submit_control(false)
                .show_with(ui, settings);
        },
        (FormState::default(), Probe::default()),
    );
    shown();
    h.run();
    assert_eq!(shown(), [("section".into(), "General".into(), false)]);
}

thread_local! {
    // Rows a `Grid` placed: (label, inline) of each field row.
    static ROWS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

// Kit grid stand-in: names field rows in its label column ([`LabelSlot::External`]).
struct Grid;

impl<K> Container<K> for Grid {
    fn contain(
        self,
        ui: &mut MineralUi<'_, K>,
        body: impl FnOnce(&mut MineralUi<'_, K>, &mut dyn Placement<K>),
    ) -> egui::Response {
        ui.scope(|ui| body(ui, &mut Grid)).response
    }
}

impl<K> Placement<K> for Grid {
    fn place(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        row: FormRow<'_>,
        _: Cell,
        render: PlaceRender<'_, K>,
    ) -> egui::Response {
        if let FormRow::Field { label, inline, .. } = row {
            ROWS.with_borrow_mut(|r| r.push((label.to_owned(), inline)));
            return render(ui, LabelSlot::External);
        }
        render(ui, LabelSlot::Own)
    }
}

thread_local! {
    // Label slot each `Slotted` field was given.
    static SLOTS: RefCell<Vec<LabelSlot>> = const { RefCell::new(Vec::new()) };
}

fn slotted(ui: &mut MineralUi<'_, TestKit>, f: &mut FieldCtx<'_, u32>) -> egui::Response {
    SLOTS.with_borrow_mut(|s| s.push(f.label_slot()));
    ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
}

#[test]
fn a_labelled_row_is_one_grid_row_with_its_fields_named_only() {
    let mut h = harness(
        |ui, value: &mut (FormState, Order)| {
            let (state, value) = value;
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.within(Grid, |f| {
                    f.labelled("Main", |f| {
                        f.within(Row::new("main"), |f| {
                            f.nested(Order::KEYS.main_item, |f| {
                                f.custom(Item::KEYS.qty, slotted);
                                f.custom(Item::KEYS.qty, slotted);
                            });
                        });
                    });
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
        ),
    );
    ROWS.with_borrow_mut(Vec::clear);
    SLOTS.with_borrow_mut(Vec::clear);
    h.run();
    let rows = ROWS.with_borrow_mut(std::mem::take);
    assert_eq!(rows.last(), Some(&("Main".to_owned(), false)), "{rows:?}");
    assert!(
        rows.iter().all(|(l, _)| l == "Main"),
        "the row's fields get no grid rows: {rows:?}"
    );
    let slots = SLOTS.with_borrow_mut(std::mem::take);
    assert!(
        !slots.is_empty() && slots.iter().all(|s| *s == LabelSlot::External),
        "{slots:?}"
    );
}

#[test]
fn a_scoped_section_heads_only_children_the_filter_keeps() {
    let mut h = harness(
        |ui, (state, value, query): &mut (FormState, Order, String)| {
            Form::new("o", value).state(state).show_with(ui, |f| {
                let mut keep = |l: &str| l.contains(query.as_str());
                f.filtered(&mut keep, |f| {
                    f.section_with("main", "Main", |f| {
                        f.nested(Order::KEYS.main_item, |f| f.show(Item::KEYS.qty));
                    });
                    f.text("after", TextRole::Body);
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
            String::new(),
        ),
    );
    shown();
    h.run();
    let all = shown();
    assert_eq!(all.first().map(|s| s.0.as_str()), Some("section"), "{all:?}");
    h.state_mut().value.2 = "zzz".into();
    h.run();
    assert!(
        shown().is_empty(),
        "no child kept: no heading, also not before later content"
    );
}

#[test]
fn a_table_fills_rows_in_column_order() {
    let rects = std::rc::Rc::new(RefCell::new(Vec::new()));
    let seen = rects.clone();
    let mut h = harness(
        move |ui, (state, value): &mut (FormState, Order)| {
            let seen = seen.clone();
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.within(Table::new("t").headings(["A", "B"]), |f| {
                    for w in [10.0, 30.0, 20.0, 5.0] {
                        let r = f.content(|ui, _| ui.allocate_response(egui::vec2(w, 8.0), egui::Sense::hover()));
                        seen.borrow_mut().push(r.rect);
                    }
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
        ),
    );
    h.run();
    rects.borrow_mut().clear();
    h.run();
    let r = rects.borrow().clone();
    assert_eq!(r.len(), 4);
    assert_eq!(r[0].top(), r[1].top(), "one row: {r:?}");
    assert!(r[2].top() > r[0].bottom(), "the third cell starts a row: {r:?}");
    assert_eq!(r[0].left(), r[2].left(), "columns align: {r:?}");
    assert_eq!(r[1].left(), r[3].left(), "columns align: {r:?}");
    assert!(r[1].left() >= r[2].right(), "a column fits its widest cell: {r:?}");
}

#[test]
fn a_table_spans_cells_and_spaces_its_rows() {
    let rects = std::rc::Rc::new(RefCell::new(Vec::new()));
    let seen = rects.clone();
    let mut h = harness(
        move |ui, (state, value): &mut (FormState, Order)| {
            let seen = seen.clone();
            Form::new("o", value).state(state).show_with(ui, |f| {
                let table = Table::new("t")
                    .headings(["A", "B", "C"])
                    .gap(4.0)
                    .row_gap(3.0)
                    .heading_gap(9.0);
                let seen_cells = seen.clone();
                let t = f.within(table, |f| {
                    let seen = seen_cells;
                    let cell = |f: &mut FormUi<'_, '_, TestKit, Order>, span: usize, w: f32| {
                        f.cell(Cell::new().span(span));
                        let r = f.content(|ui, _| ui.allocate_response(egui::vec2(w, 8.0), egui::Sense::hover()));
                        seen.borrow_mut().push(r.rect);
                    };
                    cell(f, 1, 10.0);
                    cell(f, 1, 20.0);
                    cell(f, 1, 30.0);
                    cell(f, 1, 10.0);
                    cell(f, 2, 5.0);
                    cell(f, 3, 5.0);
                });
                seen.borrow_mut().push(t.rect);
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
        ),
    );
    h.run();
    rects.borrow_mut().clear();
    h.run();
    let r = rects.borrow().clone();
    assert_eq!(r.len(), 7);
    assert_eq!(r[3].top(), r[4].top(), "the span fills its row: {r:?}");
    assert_eq!(r[4].left(), r[1].left(), "the span starts at its column: {r:?}");
    assert!(
        (r[4].right() - r[2].right()).abs() < 0.5,
        "the span reaches the last column: {r:?}"
    );
    assert!((r[3].top() - r[0].bottom() - 3.0).abs() < 0.5, "row gap: {r:?}");
    assert!(
        (r[5].top() - r[3].bottom() - 3.0).abs() < 0.5,
        "a full-width span is a row: {r:?}"
    );
    assert!((r[5].width() - (r[2].right() - r[0].left())).abs() < 0.5, "{r:?}");
    // TestKit headings are 10 high.
    assert!((r[0].top() - r[6].top() - 10.0 - 9.0).abs() < 0.5, "heading gap: {r:?}");
    assert!(
        (r[6].bottom() - r[5].bottom()).abs() < 0.5,
        "no gap after the last row: {r:?}"
    );
}

#[test]
fn a_field_with_typed_text_is_pending_with_its_draft_as_a_typed_edit() {
    type App = (FormState, Order, Option<Pending<OrderEdit>>);
    let mut h = harness(
        |ui, (state, value, pending): &mut App| {
            let r = Form::new("o", value).state(state).show_with(ui, |f| {
                f.nested(Order::KEYS.main_item, |f| {
                    f.custom(Item::KEYS.qty, |ui, f| {
                        let r = f.edit_or_blank(
                            || 0,
                            |_| {
                                let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
                                (r, Interaction::typing())
                            },
                        );
                        f.pending_value(7);
                        r
                    })
                });
            });
            *pending = r.pending;
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
            None,
        ),
    );
    h.run();
    let (state, value, pending) = &h.state().value;
    assert_eq!(
        *pending,
        Some(Pending {
            path: Order::KEYS.main_item.then(Item::KEYS.qty),
            edit: Some(OrderEdit::MainItem(ItemEdit::Qty(7))),
        }),
        "the draft reports as the edit its commit would"
    );
    assert_eq!(value.main_item.qty, 1, "not applied");
    assert!(!state.is_dirty());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrap {
    Part(Act),
}

crate::__view! {
    kit = TestKit;
    core = crate;

    fn badge(bind p: Part, loud: bool = false) -> Act {
        { if loud { actions.push(Act::Named) } }
    }

    fn host(bind p: Part) -> Wrap {
        badge(p) { loud } => Wrap::Part,
        badge(p) => Wrap::Part,
    }

    fn items(bind o: Order) {
        for (i, item) in o.items {
            i.qty
            { if f.value().qty == 2 { item.remove() } }
        }
    }
}

#[test]
fn view_maps_child_actions_and_names_default_props() {
    let mut h = harness(
        |ui, (state, value, acts): &mut (FormState, Part, Vec<Wrap>)| {
            *acts = Form::new("p", value).state(state).show_with(ui, host).inner;
        },
        (FormState::default(), Part::default(), Vec::new()),
    );
    h.run();
    assert_eq!(h.state().value.2, [Wrap::Part(Act::Named)], "only the loud badge acts");
    let mut h = harness(
        |ui, (state, value, acts): &mut (FormState, Part, Vec<Act>)| {
            *acts = Form::new("p", value)
                .state(state)
                .show_with(ui, |f| badge_with(f, BadgeProps { loud: true }))
                .inner;
        },
        (FormState::default(), Part::default(), Vec::new()),
    );
    h.run();
    assert_eq!(h.state().value.2, [Act::Named], "`_with` takes the props");
}

#[test]
fn view_loops_bind_the_list_item() {
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Order)| {
            Form::new("o", value).state(state).show_with(ui, items);
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: vec![Item { qty: 2 }, Item { qty: 3 }],
            },
        ),
    );
    h.run();
    let qty: Vec<u32> = h.state().value.1.items.iter().map(|i| i.qty).collect();
    assert_eq!(qty, [3], "the item removed itself through its handle");
}

thread_local! {
    // Changes a `Tap` reports, by salt key.
    static TAPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

// Stand-in widget whose response reads as changed when its key is in `TAPS`.
struct Tap(KeyedSalt);

impl Tap {
    fn new(salt: KeyedSalt) -> Self {
        Self(salt)
    }
}

impl crate::widget::MineralWidget for Tap {
    type Kit = TestKit;
    type State = ();
    type Output = ();

    fn id_salt(&self) -> crate::semantic::Salt {
        crate::semantic::Salt::new(self.0.key().to_owned())
    }

    fn min_target(&self, _: &MineralUi<'_, TestKit>) -> crate::layout::MinTarget {
        crate::layout::MinTarget::None
    }

    fn layout(&self, _: &MineralUi<'_, TestKit>, c: crate::layout::Constraints, (): &()) -> crate::layout::Measure {
        c.constrain(egui::vec2(4.0, 4.0)).into()
    }

    fn update(
        &mut self,
        _: &mut MineralUi<'_, TestKit>,
        frame: &crate::widget::WidgetFrame<'_>,
        (): &mut (),
    ) -> crate::widget::WidgetResponse<()> {
        let mut r = frame.response.clone();
        if TAPS.with_borrow(|t| t.iter().any(|k| k == self.0.key())) {
            r.mark_changed();
        }
        crate::widget::WidgetResponse::new(r, ())
    }

    fn semantics(
        &self,
        _: &crate::i18n::I18n,
        _: &crate::widget::WidgetResponse<()>,
        (): &(),
    ) -> Option<crate::semantic::SemanticNode> {
        None
    }
}

crate::__view! {
    kit = TestKit;
    core = crate;

    fn bar() -> Act {
        Buttons { Tap { key: "go", changed => Act::Named, } }
    }

    fn lens_flip(bind l: Lens) -> Act {
        Tap { key: "flip", changed => { set l.focal = format!("{}x", l.focal); set l.flipped = !l.flipped; } }
        bar()
    }
}

#[test]
fn view_sets_fields_as_edits_and_places_unbound_layouts() {
    let mut h = harness(
        |ui, (state, value, edits, acts): &mut (FormState, Lens, Vec<FormEdit>, Vec<Act>)| {
            let r = Form::new("l", value).state(state).show_with(ui, lens_flip);
            edits.extend(r.paths);
            acts.extend(r.inner);
        },
        (FormState::default(), Lens::default(), Vec::new(), Vec::new()),
    );
    TAPS.with_borrow_mut(|t| *t = vec!["l-flip".into()]);
    h.step();
    TAPS.with_borrow_mut(Vec::clear);
    h.run();
    let (state, value, edits, acts) = &h.state().value;
    assert!(value.flipped && value.focal == "x", "both sets ran, once");
    assert_eq!(
        edits,
        &[
            FormEdit::Field(Lens::KEYS.focal.into()),
            FormEdit::Field(Lens::KEYS.flipped.into())
        ],
        "each set is an edit"
    );
    assert!(state.is_dirty());
    assert_eq!(acts, &[] as &[Act]);
    TAPS.with_borrow_mut(|t| *t = vec!["l-go".into()]);
    h.step();
    TAPS.with_borrow_mut(Vec::clear);
    assert_eq!(
        h.state().value.3,
        [Act::Named],
        "the unbound bar acts through its caller"
    );
}

#[test]
fn a_layout_without_a_form_runs_on_a_plain_ui() {
    let mut h = harness(
        |ui, acts: &mut Vec<Act>| {
            acts.extend(layout(ui, "top", bar));
        },
        Vec::new(),
    );
    TAPS.with_borrow_mut(|t| *t = vec!["top-go".into()]);
    h.step();
    TAPS.with_borrow_mut(Vec::clear);
    assert_eq!(h.state().value, [Act::Named]);
}

#[test]
fn a_list_reports_each_rows_rect() {
    let mut h = harness(
        |ui, (state, value, rows): &mut (FormState, Order, Vec<egui::Rect>)| {
            Form::new("o", value).state(state).show_with(ui, |f| {
                *rows = f.list(Order::KEYS.items, |f, item| {
                    let h = if item.index() == 0 { 10.0 } else { 20.0 };
                    f.content(|ui, _| ui.allocate_response(egui::vec2(30.0, h), egui::Sense::hover()));
                    f.content(|ui, _| ui.allocate_response(egui::vec2(30.0, 5.0), egui::Sense::hover()));
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: vec![Item { qty: 1 }, Item { qty: 2 }],
            },
            Vec::new(),
        ),
    );
    h.run();
    let rows = h.state().value.2.clone();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].height() >= 15.0, "both children of the item: {rows:?}");
    assert!(rows[1].top() >= rows[0].bottom(), "in order: {rows:?}");
    assert!(rows[1].height() >= 25.0, "{rows:?}");
}

#[test]
fn a_label_grid_aligns_controls_beside_its_widest_label_and_stacks() {
    // (stack below, control rects)
    type Grid = (f32, Vec<egui::Rect>);
    let mut h = harness(
        |ui, (stack, seen): &mut Grid| {
            seen.clear();
            let mut rows = LabelGrid::new("g")
                .stack_below(crate::layout::StackBelow::Width(*stack))
                .label_gap(4.0)
                .row_gap(3.0)
                .begin(ui);
            for (label, required) in [("ab", false), ("abcd", true)] {
                let row = FormRow::Field {
                    label,
                    required,
                    inline: false,
                    disabled: false,
                };
                let r = rows.lay(ui, row, |ui, slot| {
                    assert_eq!(slot, LabelSlot::External);
                    ui.allocate_response(egui::vec2(50.0, 20.0), egui::Sense::click())
                });
                seen.push(r.rect);
            }
            rows.end(ui.ctx());
        },
        (0.0, Vec::new()),
    );
    h.run();
    h.run();
    let r = h.state().value.1.clone();
    // Panel margin 8.
    let left = r[0].left() - 8.0 - 30.0 - 4.0;
    assert_eq!(r[0].left(), r[1].left(), "one control column: {r:?}");
    assert!(left.abs() < 0.5, "column of the widest label, `abcd*`: {r:?}");
    assert!((r[1].top() - r[0].bottom() - 3.0).abs() < 0.5, "row gap: {r:?}");

    h.state_mut().value.0 = f32::INFINITY;
    h.run();
    let r = h.state().value.1.clone();
    assert!((r[0].left() - 8.0).abs() < 0.5, "stacked controls start the row: {r:?}");
    let spacing = h.ctx.global_style().spacing.item_spacing.y;
    assert!(
        (r[1].top() - r[0].bottom() - 3.0 - 10.0 - spacing).abs() < 0.5,
        "the label sits above: {r:?}"
    );
}

#[test]
fn a_list_reports_rows_of_fields_inside_filtered_and_tables() {
    let mut h = harness(
        |ui, (state, value, rows): &mut (FormState, Order, Vec<egui::Rect>)| {
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.filtered(&mut |_| true, |f| {
                    f.within(Table::new("t"), |f| {
                        *rows = f.list(Order::KEYS.items, |f, _| f.rest());
                    });
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: vec![Item { qty: 1 }, Item { qty: 2 }],
            },
            Vec::new(),
        ),
    );
    h.run();
    h.run();
    let rows = h.state().value.2.clone();
    assert!(
        rows.len() == 2 && rows.iter().all(|r| *r != egui::Rect::NOTHING) && rows[1].top() > rows[0].top(),
        "fields count toward their row: {rows:?}"
    );
}

#[test]
fn a_table_takes_headings_from_its_first_row_and_rows_from_list_items() {
    // (items shown, table rect, row rects)
    type App = (FormState, Order, egui::Rect, Vec<egui::Rect>);
    let mut h = harness(
        |ui, (state, value, table, rows): &mut App| {
            Form::new("o", value).state(state).show_with(ui, |f| {
                *table = f
                    .within(Table::new("t").row_gap(2.0).heading_gap(5.0), |f| {
                        *rows = f.list(Order::KEYS.items, |f, _| f.rest());
                    })
                    .rect;
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: vec![Item { qty: 1 }, Item { qty: 2 }],
            },
            egui::Rect::NOTHING,
            Vec::new(),
        ),
    );
    h.run();
    h.run();
    let (table, rows) = (h.state().value.2, h.state().value.3.clone());
    // TestKit headings are 10 high.
    assert!(
        (rows[0].top() - table.top() - 10.0 - 5.0).abs() < 0.5,
        "the field label heads: {rows:?}"
    );
    assert!(rows[1].top() > rows[0].top(), "one row per item: {rows:?}");

    h.state_mut().value.1.items.clear();
    h.run();
    h.run();
    let table = h.state().value.2;
    assert!(table.height() < 1.0, "an empty table draws nothing: {table:?}");
}

#[test]
fn a_table_with_a_column_count_breaks_rows_itself() {
    let mut h = harness(
        |ui, (state, value, seen): &mut (FormState, Order, Vec<egui::Rect>)| {
            seen.clear();
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.within(Table::new("t").columns(2).heading(1, "Y"), |f| {
                    for _ in 0..4 {
                        let r = f.content(|ui, _| ui.allocate_response(egui::vec2(10.0, 8.0), egui::Sense::hover()));
                        seen.push(r.rect);
                    }
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
            Vec::new(),
        ),
    );
    h.run();
    h.run();
    let r = h.state().value.2.clone();
    assert!(
        (r[0].top() - r[1].top()).abs() < 0.5 && r[2].top() > r[0].bottom(),
        "{r:?}"
    );
    assert!((r[0].left() - r[2].left()).abs() < 0.5, "{r:?}");
    // TestKit headings are 10 high; one heading heads the row.
    assert!(r[0].top() >= 10.0, "a sparse heading row: {r:?}");
}

#[test]
fn typing_until_blur_is_one_gesture_and_a_pick_is_its_own() {
    // (typed text, blur, pick) for the next pass; gestures seen
    type Step = (&'static str, bool, bool);
    type App = (FormState, Signup, Option<Step>, Vec<EditGesture>);
    let mut h = harness(
        |ui, (state, value, step, seen): &mut App| {
            let step = step.take();
            let r = Form::new("g", value).state(state).show_with(ui, |f| {
                f.custom(Signup::KEYS.email, |ui, c| {
                    c.edit_or_blank(String::new, |v| {
                        let (text, blur, pick) = step.unwrap_or(("", false, false));
                        v.push_str(text);
                        let base = if pick {
                            Interaction::commit()
                        } else {
                            Interaction::typing()
                        };
                        let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
                        (r, base.blur(blur))
                    })
                });
            });
            if r.gesture != EditGesture::default() {
                seen.push(r.gesture);
            }
        },
        (FormState::default(), Signup::default(), None, Vec::new()),
    );
    for step in [
        ("a", false, false),
        ("b", false, false),
        ("", true, false),
        ("c", false, true),
    ] {
        h.state_mut().value.2 = Some(step);
        h.run();
    }
    let began = EditGesture {
        began: true,
        ended: false,
    };
    let ended = EditGesture {
        began: false,
        ended: true,
    };
    let both = EditGesture {
        began: true,
        ended: true,
    };
    assert_eq!(h.state().value.3, [began, ended, both]);
}

#[derive(Default, Form)]
struct Panel {
    #[form(label = "Title")]
    title: String,
    #[form(label = "Reset")]
    reset: Action,
    #[form(nested)]
    main: Item,
    #[form(list)]
    rows: Vec<Item>,
}

fn bump(ui: &mut MineralUi<'_, TestKit>, c: &mut FieldCtx<'_, u32>) -> egui::Response {
    c.edit_or_blank(
        || 0,
        |v| {
            *v += 1;
            (
                ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover()),
                Interaction::commit(),
            )
        },
    )
}

#[test]
fn edits_come_back_typed_through_nested_values_lists_and_actions() {
    type App = (FormState, Panel, bool, Vec<PanelEdit>);
    let mut h = harness(
        |ui, (state, value, go, seen): &mut App| {
            let go = std::mem::take(go);
            let r = Form::new("p", value).state(state).show_with(ui, |f| {
                if !go {
                    return;
                }
                f.custom(Panel::KEYS.title, |ui, c| {
                    c.edit_or_blank(String::new, |v| {
                        v.push('x');
                        (
                            ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover()),
                            Interaction::typing(),
                        )
                    })
                });
                f.custom(Panel::KEYS.reset, |ui, c| {
                    c.edit(|_| {
                        let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
                        (r, Interaction::typing().activate(true))
                    })
                });
                f.nested(Panel::KEYS.main, |f| f.custom(Item::KEYS.qty, bump));
                f.list(Panel::KEYS.rows, |f, item| {
                    if item.index() == 0 {
                        f.custom(Item::KEYS.qty, bump);
                    } else {
                        item.remove();
                    }
                });
            });
            seen.extend(r.edits);
        },
        (
            FormState::default(),
            Panel {
                rows: vec![Item { qty: 1 }, Item { qty: 2 }],
                ..Panel::default()
            },
            true,
            Vec::new(),
        ),
    );
    h.run();
    assert_eq!(
        h.state().value.3,
        [
            PanelEdit::Title("x".into()),
            PanelEdit::Reset,
            PanelEdit::Main(ItemEdit::Qty(1)),
            PanelEdit::Rows(ListEdit::Item {
                index: 0,
                edit: ItemEdit::Qty(2)
            }),
            PanelEdit::Rows(ListEdit::Removed { index: 1 }),
        ]
    );
}

#[test]
fn a_clicked_action_leaves_the_form_clean() {
    let mut h = harness(
        |ui, (state, value, edits): &mut (FormState, Panel, Vec<PanelEdit>)| {
            let r = Form::new("p", value).state(state).show_with(ui, |f| {
                f.custom(Panel::KEYS.reset, |ui, c| {
                    c.edit(|_| {
                        let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
                        (r, Interaction::typing().activate(true))
                    })
                });
            });
            edits.extend(r.edits);
        },
        (FormState::default(), Panel::default(), Vec::new()),
    );
    h.run();
    assert!(h.state().value.2.contains(&PanelEdit::Reset));
    assert!(!h.state().value.0.is_dirty());
}

#[test]
fn an_inline_label_stays_with_its_field_under_a_labelled_group() {
    let mut h = harness(
        |ui, value: &mut (FormState, Order)| {
            let (state, value) = value;
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.within(Grid, |f| {
                    f.labelled("Main", |f| {
                        f.nested(Order::KEYS.main_item, |f| {
                            f.custom(Item::KEYS.qty, slotted);
                            f.inline_label().custom(Item::KEYS.qty, slotted);
                        });
                    });
                    f.nested(Order::KEYS.main_item, |f| {
                        f.inline_label().custom(Item::KEYS.qty, slotted);
                    });
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
        ),
    );
    ROWS.with_borrow_mut(Vec::clear);
    SLOTS.with_borrow_mut(Vec::clear);
    h.run();
    let slots = SLOTS.with_borrow_mut(std::mem::take);
    assert_eq!(
        slots[slots.len() - 3..],
        [LabelSlot::External, LabelSlot::Own, LabelSlot::External]
    );
    let rows = ROWS.with_borrow_mut(std::mem::take);
    assert_eq!(rows.last(), Some(&("Qty".to_owned(), true)), "{rows:?}");
}

#[test]
fn a_form_without_app_state_keeps_it_in_memory_and_reports_dirty_and_valid() {
    type App = (Item, bool, Vec<(bool, bool)>);
    let mut h = harness(
        |ui, (value, edit, seen): &mut App| {
            let edit = std::mem::take(edit);
            let r = Form::new("m", value).show_with(ui, |f| {
                if edit {
                    f.set(Item::KEYS.qty, 0);
                }
            });
            seen.push((r.dirty, r.valid));
        },
        (Item { qty: 1 }, false, Vec::new()),
    );
    h.run();
    h.state_mut().value.1 = true;
    h.run();
    h.run();
    let seen = &h.state().value.2;
    assert_eq!(seen.first(), Some(&(false, true)));
    assert_eq!(
        seen.last(),
        Some(&(true, false)),
        "dirty stays across passes, 0 breaks the rule: {seen:?}"
    );
}

#[derive(Default, Form)]
struct Count {
    n: u32,
}

#[test]
fn a_mixed_field_edited_without_a_blank_writes_the_bound_value() {
    let mut h = harness(
        |ui, (value, mixed): &mut (Count, bool)| {
            let fields = [FieldPath::from(Count::KEYS.n)];
            Form::new("c", value).mixed(&fields).show_with(ui, |f| {
                f.custom(Count::KEYS.n, |ui, c| {
                    *mixed = c.mixed();
                    c.edit(|n| {
                        *n = 7;
                        (
                            ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover()),
                            Interaction::commit(),
                        )
                    })
                });
            });
        },
        (Count { n: 5 }, false),
    );
    h.run();
    assert!(h.state().value.1, "the field is mixed");
    assert_eq!(h.state().value.0.n, 7);
}

#[test]
fn mixed_all_marks_every_field() {
    let mut h = harness(
        |ui, (value, seen): &mut (Panel, Vec<bool>)| {
            seen.clear();
            Form::new("m", value).mixed_all().show_with(ui, |f| {
                f.custom(Panel::KEYS.title, |ui, c| {
                    seen.push(c.mixed());
                    ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
                });
                f.nested(Panel::KEYS.main, |f| {
                    f.custom(Item::KEYS.qty, |ui, c| {
                        seen.push(c.mixed());
                        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
                    })
                });
            });
        },
        (Panel::default(), Vec::new()),
    );
    h.run();
    assert_eq!(h.state().value.1, [true, true]);
}

#[test]
fn a_label_grid_takes_a_least_or_fixed_label_width_and_a_least_row_height() {
    // (grid, control rects)
    type Grid = (fn(LabelGrid) -> LabelGrid, Vec<egui::Rect>);
    let mut h = harness(
        |ui, (grid, seen): &mut Grid| {
            seen.clear();
            let mut rows = grid(LabelGrid::new("g").label_gap(4.0).row_gap(0.0)).begin(ui);
            for _ in 0..2 {
                let row = FormRow::Field {
                    label: "ab",
                    required: false,
                    inline: false,
                    disabled: false,
                };
                let r = rows.lay(ui, row, |ui, _| {
                    ui.allocate_response(egui::vec2(50.0, 20.0), egui::Sense::click())
                });
                seen.push(r.rect);
            }
            rows.end(ui.ctx());
        },
        (
            (|g: LabelGrid| g.min_label_width(100.0).min_row_height(40.0)) as fn(LabelGrid) -> LabelGrid,
            Vec::new(),
        ),
    );
    h.run();
    h.run();
    let r = h.state().value.1.clone();
    // Panel margin 8.
    assert!(
        (r[0].left() - 8.0 - 100.0 - 4.0).abs() < 0.5,
        "least width over the 15 wide label: {r:?}"
    );
    let spacing = h.ctx.global_style().spacing.item_spacing.y;
    assert!(
        (r[1].top() - r[0].top() - 40.0 - spacing).abs() < 0.5,
        "least row height: {r:?}"
    );

    h.state_mut().value.0 = |g: LabelGrid| g.min_label_width(100.0).label_width(5.0);
    h.run();
    h.run();
    let r = h.state().value.1.clone();
    assert!(
        (r[0].left() - 8.0 - 5.0 - 4.0).abs() < 0.5,
        "fixed width under the label's: {r:?}"
    );
}

thread_local! {
    static KIT_MIN_ROW: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    static TOPS: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

fn topped(ui: &mut MineralUi<'_, TestKit>, _: &mut FieldCtx<'_, u32>) -> egui::Response {
    let r = ui.allocate_response(egui::vec2(20.0, 10.0), egui::Sense::hover());
    TOPS.with_borrow_mut(|t| t.push(r.rect.top()));
    r
}

// Top-to-top distance of two fields, a row each, in `container` under a kit least row height of `kit_min`.
fn field_pitch<C: Container<TestKit>>(kit_min: f32, container: impl Fn() -> C) -> f32 {
    KIT_MIN_ROW.set(kit_min);
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Order)| {
            TOPS.with_borrow_mut(Vec::clear);
            Form::new("o", value).state(state).show_with(ui, |f| {
                f.within(container(), |f| {
                    f.nested(Order::KEYS.main_item, |f| {
                        f.custom(Item::KEYS.qty, topped);
                        f.end_row();
                        f.custom(Item::KEYS.qty, topped);
                    });
                });
            });
        },
        (
            FormState::default(),
            Order {
                main_item: Item { qty: 1 },
                items: Vec::new(),
            },
        ),
    );
    h.run();
    h.run();
    KIT_MIN_ROW.set(0.0);
    let tops = TOPS.with_borrow(Clone::clone);
    tops[1] - tops[0]
}

#[test]
fn the_kit_least_row_height_reaches_every_field_container_and_each_overrides_it() {
    fn check<C: Container<TestKit>>(name: &str, plain: impl Fn() -> C + Copy, own: impl Fn() -> C) {
        let (none, kit, over) = (
            field_pitch(0.0, plain),
            field_pitch(40.0, plain),
            field_pitch(40.0, own),
        );
        assert!(none < 40.0, "{name} without a least height: {none}");
        assert!(kit >= 40.0, "{name} takes the kit's: {kit}");
        assert!(over < 40.0, "{name} overrides the kit's: {over}");
    }
    check("column", Column::new, || Column::new().min_row_height(0.0));
    check(
        "label grid",
        || LabelGrid::new("g"),
        || LabelGrid::new("g").min_row_height(0.0),
    );
    check("table", || Table::new("t"), || Table::new("t").min_row_height(0.0));
}

#[derive(Default, Form)]
struct Source {
    #[form(nested)]
    array: Option<Item>,
}

#[test]
fn an_optional_nested_value_shows_while_present_and_reports_set_and_inner_edits() {
    // (value, set it this pass, edits, qty fields shown)
    type App = (Source, Option<Option<Item>>, Vec<SourceEdit>, usize);
    let mut h = harness(
        |ui, (value, set, seen, shown): &mut App| {
            let set = set.take();
            let r = Form::new("s", value).show_with(ui, |f| {
                if let Some(v) = set {
                    f.set_optional(Source::KEYS.array, v);
                }
                *shown += usize::from(
                    f.optional(Source::KEYS.array, |f| f.custom(Item::KEYS.qty, bump))
                        .is_some(),
                );
            });
            seen.extend(r.edits);
        },
        (Source::default(), None, Vec::new(), 0),
    );
    h.run();
    assert_eq!(h.state().value.3, 0, "absent: no fields");
    assert_eq!(h.state().value.2, []);

    h.state_mut().value.1 = Some(Some(Item { qty: 4 }));
    h.run();
    let (value, _, seen, shown) = &h.state().value;
    assert!(*shown >= 1, "present: its fields show");
    assert_eq!(seen[0], SourceEdit::Array(OptionEdit::Set(Some(Item { qty: 4 }))));
    assert!(
        seen[1..]
            .iter()
            .all(|e| matches!(e, SourceEdit::Array(OptionEdit::Inner(ItemEdit::Qty(_))))),
        "edits inside stay inside: {seen:?}"
    );
    assert!(value.array.as_ref().is_some_and(|a| a.qty > 4));
}
