//! The core text field (`egui_mineral::text::TextField`) through this kit's `TextChrome`.

use egui::{Event, Key};
use egui_mineral::{form::Form, range::RangeModel, select::Check, semantic::Role};
use egui_mineral_fluent::{icons::ICON_DISMISS, prelude::*};

use crate::support::*;

#[test]
fn a_masked_field_reads_as_bullets_until_its_reveal_button_flips_it() {
    let mut h = harness("secret".to_owned(), |ui, v| {
        ui.mineral(TextField::new("pw", "Password", v).masked(true));
    });
    h.run();
    let n = h.node("pw-field");
    assert_eq!((n.role, n.value.as_deref()), (Role::PasswordInput, Some("******")));
    let reveal = h.node("pw-field-reveal");
    assert_eq!(
        (reveal.name.as_str(), reveal.state.checked),
        ("Show password", Some(Check::Unchecked))
    );
    h.click("pw-field-reveal");
    h.run();
    assert_eq!(h.node("pw-field").value.as_deref(), Some("secret"));
    let reveal = h.node("pw-field-reveal");
    assert_eq!(
        (reveal.name.as_str(), reveal.state.checked),
        ("Hide password", Some(Check::Checked))
    );
}

#[test]
fn a_multiline_masked_field_has_no_reveal_button() {
    let mut h = harness(String::new(), |ui, v| {
        ui.mineral(TextField::new("pw", "Password", v).masked(true).rows(3));
    });
    h.run();
    assert!(h.tree().find_key("pw-field-reveal").is_none());
}

#[test]
fn a_reveal_left_on_stays_masked_once_a_trailing_icon_takes_its_slot() {
    let mut h = harness((String::new(), false), |ui, (v, clear)| {
        let field = TextField::new("pw", "Password", v).masked(true);
        ui.mineral(if *clear {
            field.trailing_icon(ICON_DISMISS, "Clear")
        } else {
            field
        });
    });
    h.run();
    h.click("pw-field-reveal");
    h.run();
    h.state_mut().value.0 = "secret".to_owned();
    h.state_mut().value.1 = true;
    h.run();
    assert_eq!(h.node("pw-field").value.as_deref(), Some("******"));
}

#[derive(Default)]
struct Typed {
    value: String,
    pending: bool,
    submitted: bool,
    trailing: bool,
}

#[test]
fn a_buffered_field_holds_typing_until_enter_and_its_trailing_button_reports_clicks() {
    let mut h = harness(Typed::default(), |ui, t| {
        let r = ui.mineral(
            TextField::new("n", "Name", &mut t.value)
                .commit_on_submit(true)
                .trailing_icon(egui_mineral_fluent::icons::ICON_DISMISS, "Clear"),
        );
        t.pending = r.output().pending;
        t.submitted |= r.output().submitted;
        t.trailing |= r.output().trailing_clicked;
    });
    h.run();
    h.click("n-field");
    h.event(Event::Text("ab".into()));
    h.run();
    assert_eq!(h.state().value.value, "", "the draft holds the text");
    assert!(h.state().value.pending);
    assert_eq!(h.node("n-field").value.as_deref(), Some("ab"));
    h.press(Key::Enter);
    assert_eq!(h.state().value.value, "ab");
    assert!(h.state().value.submitted && !h.state().value.pending);
    assert_eq!(h.node("n-field-trailing").name, "Clear");
    h.click("n-field-trailing");
    assert!(h.state().value.trailing);
}

#[test]
fn the_support_row_shows_the_error_over_the_help_and_counts_characters() {
    let p = render(|ui| {
        let mut v = "abc".to_owned();
        ui.mineral(
            TextField::new("c", "Code", &mut v)
                .supporting("Six letters")
                .error("Too short")
                .max_chars(6),
        );
    });
    assert!(p.text("Too short").height() > 0.0);
    assert!(p.text("3/6").height() > 0.0);
    let mut h = harness("abc".to_owned(), |ui, v| {
        ui.mineral(TextField::new("c", "Code", v).error("Too short").required(true));
    });
    h.run();
    let n = h.node("c-field");
    assert!(n.state.invalid && n.state.required);
    assert_eq!(n.name, "Code", "the required mark stays out of the name");
}

#[test]
fn spin_and_combo_semantics_take_the_role() {
    let mut h = harness((String::new(), String::new()), |ui, (a, b)| {
        let range = RangeModel::new(0.0, 10.0).numeric(0.0);
        ui.mineral(TextField::new("s", "Count", a).spin(Some(range)));
        ui.mineral(TextField::new("c", "City", b).expanded(Some(true)));
    });
    h.run();
    let spin = h.node("s-field");
    assert_eq!(spin.role, Role::SpinButton);
    assert!(spin.state.range.is_some());
    let combo = h.node("c-field");
    assert_eq!((combo.role, combo.state.expanded), (Role::ComboBox, Some(true)));
}

#[derive(Default, Form)]
struct Contact {
    #[form(label = "Name", required)]
    name: String,
    #[form(label = "Note")]
    note: Option<String>,
}

#[derive(Default)]
struct Shown {
    contact: Contact,
    submitted: bool,
}

#[test]
fn text_form_fields_bind_strings_and_optional_strings() {
    let mut h = harness(Shown::default(), |ui, s| {
        let r = Form::new("f", &mut s.contact).show_all(ui);
        s.submitted |= r.submitted;
    });
    h.run();
    assert!(h.node("f-name-field").state.required);
    h.click("f-note-field");
    h.event(Event::Text("hi".into()));
    h.run();
    assert_eq!(h.state().value.contact.note.as_deref(), Some("hi"));
    h.press(Key::Backspace);
    h.press(Key::Backspace);
    assert_eq!(h.state().value.contact.note, None, "empty text binds None");
    h.click("f-name-field");
    h.event(Event::Text("Ada".into()));
    h.run();
    h.press(Key::Enter);
    assert_eq!(h.state().value.contact.name, "Ada");
    assert!(h.state().value.submitted, "Enter in a single-line field submits");
}

#[test]
fn a_trailing_icon_takes_the_reveal_slot_and_a_decoration_has_no_node() {
    let mut h = harness((String::new(), String::new()), |ui, (a, b)| {
        ui.mineral(
            TextField::new("pw", "Password", a)
                .masked(true)
                .trailing_icon(egui_mineral_fluent::icons::ICON_DISMISS, "Clear"),
        );
        ui.mineral(TextField::new("d", "Amount", b).trailing_decoration(egui_mineral_fluent::icons::ICON_DISMISS));
    });
    h.run();
    assert!(h.tree().find_key("pw-field-reveal").is_none());
    assert_eq!(h.node("pw-field-trailing").name, "Clear");
    assert!(h.tree().find_key("d-field-trailing").is_none());
    assert!(h.tree().find_key("d-field-reveal").is_none());
}

#[test]
fn invalid_marks_the_field_without_a_message() {
    let mut h = harness(String::new(), |ui, v| {
        ui.mineral(TextField::new("c", "Code", v).invalid(true).supporting("Six letters"));
    });
    h.run();
    assert!(h.node("c-field").state.invalid);
    let p = render(|ui| {
        let mut v = String::new();
        ui.mineral(
            TextField::new("c", "Code", &mut v)
                .invalid(true)
                .supporting("Six letters"),
        );
    });
    assert!(p.text("Six letters").height() > 0.0, "the supporting text stays");
}

#[test]
fn trailing_buttons_follow_the_field_size() {
    let mut h = harness((String::new(), String::new()), |ui, (a, b)| {
        ui.mineral(
            TextField::new("s", "Small", a)
                .size(Size::Small)
                .trailing_icon(ICON_DISMISS, "Clear"),
        );
        ui.mineral(
            TextField::new("l", "Large", b)
                .size(Size::Large)
                .trailing_icon(ICON_DISMISS, "Clear"),
        );
    });
    h.run();
    let (small, large) = (h.node("s-field-trailing").rect, h.node("l-field-trailing").rect);
    assert!(small.width() < large.width(), "{small:?} vs {large:?}");
}

#[test]
fn a_textarea_keeps_its_trailing_button_in_the_first_line() {
    let mut h = harness(String::new(), |ui, v| {
        ui.mineral(
            TextField::new("n", "Notes", v)
                .rows(4)
                .trailing_icon(ICON_DISMISS, "Clear"),
        );
    });
    h.run();
    let (field, button) = (h.node("n-field").rect, h.node("n-field-trailing").rect);
    assert!(button.bottom() < field.center().y, "{button:?} in {field:?}");
}

#[test]
fn a_growing_field_at_one_line_keeps_the_textarea_geometry() {
    let mut h = harness((String::new(), String::new()), |ui, (a, b)| {
        ui.mineral(TextField::new("g", "Grow", a).grow_rows(3));
        ui.mineral(TextField::new("t", "Area", b).rows(2));
    });
    h.run();
    let (grow, area) = (h.node("g-field").rect, h.node("t-field").rect);
    assert_eq!(
        grow.height(),
        area.height(),
        "both clamp to the textarea minimum height"
    );
}
