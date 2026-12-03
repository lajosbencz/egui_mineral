//! The core number field (`egui_mineral::number::NumberField`) through this kit's `NumberChrome`.

use egui::{Event, Key, Modifiers};
use egui_mineral::range::RangeModel;
use egui_mineral_material::prelude::*;

use crate::support::*;

#[test]
fn a_step_button_at_its_bound_is_disabled() {
    let mut h = harness(SCREEN, 3.0, |ui, v| {
        ui.mineral(NumberField::new("n", "Qty", RangeModel::new(0.0, 3.0).step(1.0), v));
    });
    h.run();
    assert!(h.node("n-increment").state.disabled);
    assert!(!h.node("n-decrement").state.disabled);
    h.click("n-decrement");
    h.run();
    assert_eq!(h.state().value, 2.0);
}

#[test]
fn a_form_number_writes_typed_text_live() {
    use egui_mineral::form::{Form, FormState};

    #[derive(Default, Form)]
    struct Order {
        #[form(range = 0.0..=99.0)]
        count: u8,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Order::default()),
        |ui, (state, value)| {
            Form::new("f", value).state(state).show_all(ui);
        },
    );
    h.run();
    h.click("f-count-field");
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text("7".into()));
    h.run();
    assert_eq!(h.state().value.1.count, 7);
}

#[test]
fn a_form_number_takes_placement_props() {
    use egui_mineral_material::egui_mineral::form::Form;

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
