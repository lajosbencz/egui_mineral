//! The core number field (`egui_mineral::number::NumberField`) through this kit's `NumberChrome`.

use egui::{Event, Key, Modifiers, vec2};
use egui_mineral::range::RangeModel;
use egui_mineral_fluent::prelude::*;

use crate::support::{FluentHarness, harness};

// react-spinbutton: the 24 wide step column, 16 tall medium buttons.
const COLUMN: f32 = 24.0;
const BUTTON: f32 = 16.0;

fn spin(ui: &mut FluentUi<'_>, (v, clamped): &mut (f64, bool)) {
    let r = ui.mineral(SpinButton::new("s", "Qty", RangeModel::new(0.0, 3.0).step(1.0), v));
    *clamped |= r.output().clamped;
}

#[test]
fn the_step_column_increments_on_top_and_decrements_below() {
    let mut h = harness((1.0, false), spin);
    h.run();
    let field = h.rect("s-field");
    let x = field.right() - COLUMN / 2.0;
    h.click_at(egui::pos2(x, field.top() + BUTTON / 2.0));
    assert_eq!(h.state().value.0, 2.0);
    h.click_at(egui::pos2(x, field.bottom() - BUTTON / 2.0));
    h.click_at(egui::pos2(x, field.bottom() - BUTTON / 2.0));
    assert_eq!(h.state().value.0, 0.0);
}

#[test]
fn a_step_button_at_its_bound_is_inert() {
    let mut h = harness((3.0, false), spin);
    h.run();
    let field = h.rect("s-field");
    h.click_at(egui::pos2(field.right() - COLUMN / 2.0, field.top() + BUTTON / 2.0));
    assert_eq!(h.state().value, (3.0, false), "no step, so no clamp");
}

#[test]
fn the_wheel_over_the_focused_field_steps() {
    let mut h = harness((1.0, false), spin);
    h.run();
    h.click("s-field");
    h.hover_at(h.rect("s-field").center());
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(16);
    assert_eq!(h.state().value.0, 2.0);
}

#[test]
fn a_form_number_buffers_typed_text_until_enter() {
    use egui_mineral_fluent::egui_mineral::form::{Form, FormState};

    #[derive(Default, Form)]
    struct Order {
        #[form(range = 0.0..=99.0)]
        count: u8,
    }

    let mut h = harness((FormState::default(), Order::default()), |ui, (state, value)| {
        Form::new("f", value).state(state).show_all(ui);
    });
    h.run();
    h.click("f-count-field");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text("7".into()));
    h.run();
    assert_eq!(h.state().value.1.count, 0, "typed text waits");
    h.press(Key::Enter);
    assert_eq!(h.state().value.1.count, 7);
}

#[test]
fn a_form_number_takes_placement_props() {
    use egui_mineral_fluent::egui_mineral::form::Form;

    #[derive(Default, Form)]
    struct Price {
        #[form(range = 1.0..=99.0)]
        amount: u8,
    }

    let p = crate::support::render(|ui| {
        let mut v = Price { amount: 5 };
        Form::new("f", &mut v).show_with(ui, |f| {
            f.show_with(Price::KEYS.amount, |p| p.prefix("$").suffix("EUR"));
        });
    });
    p.text("$");
    p.text("EUR");
}
