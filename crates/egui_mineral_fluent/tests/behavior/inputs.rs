use egui::{Event, Key};
use egui_mineral::{
    edit::EditEvent,
    select::{Check, Selection},
};
use egui_mineral_fluent::inputs::ColorPicker;
use egui_mineral_fluent::inputs::{Swatch, SwatchPicker};
use egui_mineral_fluent::{
    egui_mineral::{number::ScrubRate, range::RangeModel},
    inputs::{
        Checkbox, Combobox, Dropdown, Field, InfoLabel, ListEntry, ListOption, OptionGroup, RadioGroup, RadioOption,
        RangeSlider, Rating, SearchBox, Select, Slider, SpinButton, Switch, TextField, TimePicker, Validation,
    },
};

use egui_mineral_fluent::{
    egui_mineral::{
        date::{Date, Weekday},
        semantic::Role,
    },
    inputs::{Calendar, DatePicker, TagPicker, TagPickerControl},
};

use crate::support::{FluentHarness, harness};

#[test]
fn checkbox_flips_and_mixed_resolves_to_checked() {
    let mut h = harness((false, 0), |ui, (on, changes)| {
        changes_if(ui.mineral(Checkbox::new("c", "Check", on)).changed(), changes);
    });
    h.run();
    h.click("c-checkbox");
    assert_eq!(h.state().value, (true, 1));
    assert_eq!(h.node("c-checkbox").state.checked, Some(Check::Checked));

    let mut m = harness(false, |ui, on| {
        ui.mineral(Checkbox::new("c", "Check", on).mixed(true));
    });
    m.run();
    assert_eq!(m.node("c-checkbox").state.checked, Some(Check::Mixed));
    m.click("c-checkbox");
    assert!(m.state().value, "the next activation checks the box");
}

fn changes_if(changed: bool, count: &mut u32) {
    *count += u32::from(changed);
}

#[test]
fn disabled_switch_ignores_clicks() {
    let mut h = harness(false, |ui, on| {
        ui.mineral(Switch::new("s", "Switch", on).disabled(true));
    });
    h.run();
    h.click("s-switch");
    assert!(!h.state().value);
    assert!(h.node("s-switch").state.disabled);
}

#[test]
fn switch_toggles() {
    let mut h = harness(false, |ui, on| {
        ui.mineral(Switch::new("s", "Switch", on));
    });
    h.run();
    h.click("s-switch");
    assert!(h.state().value);
    assert_eq!(h.node("s-switch").state.checked, Some(Check::Checked));
}

#[test]
fn radio_group_picks_by_click_and_arrow_key() {
    let mut h = harness(0_usize, |ui, v| {
        RadioGroup::new("g", "Fruit", v)
            .items(
                ["A", "B", "C"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, l)| (i, RadioOption::new(l))),
            )
            .show(ui);
    });
    h.run();
    h.click("g-2-radio");
    assert_eq!(h.state().value, 2);
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value, 1, "arrow keys move the selection");
    assert_eq!(h.node("g-1-radio").state.checked, Some(Check::Checked));
}

#[test]
fn slider_steps_by_keyboard() {
    let mut h = harness(40.0, |ui, v| {
        ui.mineral(Slider::new("s", "Volume", RangeModel::new(0.0, 100.0).step(10.0), v));
    });
    h.run();
    h.press(Key::Tab);
    h.press(Key::ArrowRight);
    assert_eq!(h.state().value, 50.0);
    h.press(Key::End);
    assert_eq!(h.state().value, 100.0);
}

#[test]
fn range_slider_exposes_a_node_per_thumb_and_keeps_them_ordered() {
    let mut h = harness([20.0, 30.0], |ui, v| {
        ui.mineral(RangeSlider::new(
            "r",
            "Price",
            RangeModel::new(0.0, 100.0).step(10.0),
            v,
        ));
    });
    h.run();
    assert_eq!(h.node("r-slider-start").name, "Price start");
    assert_eq!(h.node("r-slider-end").name, "Price end");
    h.press(Key::Tab);
    h.press(Key::ArrowRight);
    assert_eq!(h.state().value, [30.0, 30.0], "Tab reaches the start thumb");
    h.press(Key::End);
    let v = h.state().value;
    assert_eq!(v, [30.0, 30.0], "the start thumb stops at the end thumb");
    h.press(Key::Tab);
    h.press(Key::End);
    assert_eq!(h.state().value, [30.0, 100.0], "the end thumb is its own Tab stop");
}

#[test]
fn range_slider_binds_integers_in_whole_steps() {
    let mut h = harness([2u8, 5], |ui, v| {
        ui.mineral(RangeSlider::new("r", "Count", RangeModel::new(0.0, 10.0).step(0.5), v));
    });
    h.run();
    let track = h.rect("r-range-slider");
    h.click_at(track.lerp_inside(egui::vec2(0.3, 0.5)));
    assert_eq!(h.state().value, [3, 5], "the nearer thumb lands on a whole value");
}

#[test]
fn spin_button_steps_with_arrow_keys_and_reports_changed() {
    let mut h = harness(10.0, |ui, v| {
        ui.mineral(SpinButton::new("s", "Qty", RangeModel::new(0.0, 20.0).step(1.0), v));
    });
    h.run();
    h.press(Key::Tab);
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value, 11.0);
    h.press(Key::ArrowDown);
    h.press(Key::ArrowDown);
    assert_eq!(h.state().value, 9.0);
}

#[test]
fn optional_spin_button_clears_to_none_and_reports_clamps() {
    let mut h = harness((Some(3.0), false), |ui, (v, clamped)| {
        let r = ui.mineral(SpinButton::optional("s", "Qty", RangeModel::new(0.0, 5.0).step(1.0), v));
        *clamped |= r.output().clamped;
    });
    h.run();
    h.press(Key::Tab);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.press(Key::Backspace);
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.0, Some(0.0), "first step from blank");
    h.event(Event::Text("9".into()));
    h.press(Key::Enter);
    assert_eq!(h.state().value, (Some(5.0), true), "09 is past the bound");
    h.click("s-field");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.press(Key::Backspace);
    h.press(Key::Enter);
    assert_eq!(h.state().value.0, None, "blank text binds None");
}

#[test]
fn spin_button_scrubs_doublings_on_a_log_range() {
    let mut h = harness(100.0_f64, |ui, v| {
        let range = RangeModel::new(1.0, 1e6).scale(egui_mineral::range::Scale::Log);
        ui.mineral(SpinButton::new("s", "Freq", range, v).scrub(ScrubRate::Pixels(20.0)));
    });
    h.run();
    let from = h.rect("s-field").left_center() + egui::vec2(12.0, 0.0);
    h.hover_at(from);
    h.drag_at(from);
    for dx in [8.0, 20.0, 40.0] {
        h.hover_at(from + egui::vec2(dx, 0.0));
    }
    h.drop_at(from + egui::vec2(40.0, 0.0));
    h.run();
    let v = h.state().value;
    assert!((v - 400.0).abs() < 1e-6, "two doublings: {v}");
}

#[test]
fn spin_button_scrubs_and_selects_after_a_step() {
    let mut h = harness(5.0, |ui, v| {
        let range = RangeModel::new(0.0, 100.0).step(1.0);
        ui.mineral(
            SpinButton::new("s", "Qty", range, v)
                .scrub(ScrubRate::Pixels(4.0))
                .select_on_step(true),
        );
    });
    h.run();
    let from = h.rect("s-field").left_center() + egui::vec2(12.0, 0.0);
    h.hover_at(from);
    h.drag_at(from);
    for dx in [8.0, 20.0, 40.0] {
        h.hover_at(from + egui::vec2(dx, 0.0));
    }
    h.drop_at(from + egui::vec2(40.0, 0.0));
    h.run();
    assert_eq!(h.state().value, 15.0, "40 points at 4 per step");
    h.press(Key::Tab);
    h.press(Key::ArrowUp);
    h.event(Event::Text("7".into()));
    h.press(Key::Enter);
    assert_eq!(h.state().value, 7.0, "the step selected the text");
}

#[test]
fn rating_picks_by_click_and_keys() {
    let mut h = harness(1.0, |ui, v| {
        ui.mineral(Rating::new("r", "Rating", v));
    });
    h.run();
    let r = h.rect("r-rating");
    h.click_at(r.right_center() - egui::vec2(1.0, 0.0));
    assert_eq!(h.state().value, 5.0);
    h.press(Key::ArrowLeft);
    assert_eq!(h.state().value, 4.0);
}

#[test]
fn input_takes_typed_text() {
    let mut h = harness(String::new(), |ui, text| {
        ui.mineral(TextField::new("i", "Name", text));
    });
    h.run();
    h.click("i-field");
    h.event(Event::Text("ab".into()));
    h.run();
    assert_eq!(h.state().value, "ab");
}

#[test]
fn buffered_input_commits_on_enter_and_reverts_on_escape() {
    let mut h = harness((String::from("a"), Vec::new()), |ui, (text, events)| {
        let r = ui.mineral(TextField::new("i", "Name", text).commit_on_submit(true));
        events.extend(r.output().edit);
    });
    h.run();
    h.click("i-field");
    h.event(Event::Text("b".into()));
    h.run();
    assert_eq!(h.state().value.0, "a", "typing stays in the draft");
    assert_eq!(h.node("i-field").value.as_deref(), Some("ab"));
    h.press(Key::Enter);
    assert_eq!(h.state().value.0, "ab");
    assert_eq!(std::mem::take(&mut h.state_mut().value.1), [EditEvent::Committed]);

    h.click("i-field");
    h.event(Event::Text("c".into()));
    h.run();
    h.press(Key::Escape);
    assert_eq!(h.state().value.0, "ab", "escape restores the committed value");
    assert_eq!(h.state().value.1, [EditEvent::Cancelled]);
}

#[test]
fn search_box_clears_by_escape_and_by_its_dismiss_button() {
    let mut h = harness((String::from("abc"), false), |ui, (text, cleared)| {
        *cleared |= ui
            .mineral(SearchBox::new("s", "Search", text))
            .output()
            .trailing_clicked;
    });
    h.run();
    assert!(
        h.tree().find_key("s-search-box-trailing").is_none(),
        "hidden until focused"
    );
    h.click("s-search-box");
    h.run();
    assert_eq!(h.node("s-search-box-trailing").name, "Clear text");
    h.click("s-search-box-trailing");
    assert_eq!(
        h.state().value,
        (String::new(), true),
        "the dismiss click is the trailing click"
    );
    assert!(h.focused("s-search-box"), "focus stays in the text");
    assert_eq!(
        h.node("s-search-box").role,
        egui_mineral_fluent::egui_mineral::semantic::Role::SearchInput
    );
    h.event(Event::Text("x".to_owned()));
    h.run();
    h.press(Key::Escape);
    assert_eq!(h.state().value.0, "");
}

#[test]
fn field_hands_its_state_to_the_control_and_names_its_messages() {
    let h = harness(String::new(), |ui, text| {
        Field::new("f")
            .label("Email")
            .hint("Work address")
            .validation(Validation::Error, "Invalid")
            .show(ui, |ui, cx| {
                ui.mineral(
                    TextField::new("f-in", "Email", text)
                        .label_visible(false)
                        .invalid(cx.validation == Some(Validation::Error)),
                )
            });
    });
    assert!(h.node("f-in-field").state.invalid);
    assert_eq!(h.node("f-validation-message").name, "Invalid");
    assert_eq!(h.node("f-hint").name, "Work address");
    assert_eq!(h.node("f-label").name, "Email");
}

#[test]
fn info_label_button_toggles_expanded() {
    let mut h = harness((), |ui, ()| {
        ui.mineral(InfoLabel::new("il", "Label", "Help"));
    });
    h.run();
    assert_eq!(h.node("il-info-button").state.expanded, Some(false));
    h.click("il-info-button");
    assert_eq!(h.node("il-info-button").state.expanded, Some(true));
}

fn animals() -> Vec<ListEntry<&'static str>> {
    vec![
        OptionGroup::new("Land")
            .items([("cat", ListOption::new("Cat")), ("dog", ListOption::new("Dog"))])
            .into(),
        ("bird", ListOption::new("Bird")).into(),
    ]
}

#[test]
fn dropdown_opens_picks_and_closes() {
    let mut h = harness(Selection::<&str>::single(), |ui, sel| {
        ui.mineral(Dropdown::multi("d", "Pet", sel).items(animals()));
    });
    h.run();
    assert_eq!(h.node("d-dropdown").state.expanded, Some(false));
    h.click("d-dropdown");
    h.run();
    assert_eq!(h.node("d-dropdown").state.expanded, Some(true));
    h.click("d-dropdown-dog-option");
    h.run();
    assert!(h.state().value.is_selected(&"dog"));
    assert_eq!(h.node("d-dropdown").state.expanded, Some(false));
    assert_eq!(h.node("d-dropdown").value.as_deref(), Some("Dog"));
}

#[test]
fn dropdown_keyboard_opens_and_commits() {
    let mut h = harness(Selection::<&str>::single(), |ui, sel| {
        ui.mineral(Dropdown::multi("d", "Pet", sel).items(animals()));
    });
    h.run();
    h.click("d-dropdown");
    h.press(Key::ArrowDown);
    h.press(Key::Enter);
    assert_eq!(h.node("d-dropdown").state.expanded, Some(false));
    assert_eq!(h.state().value.len(), 1);
}

#[test]
fn multiselect_dropdown_keeps_the_list_open_and_joins_texts() {
    let mut h = harness(Selection::<&str>::multiple(), |ui, sel| {
        ui.mineral(Dropdown::multi("d", "Pet", sel).items(animals()));
    });
    h.run();
    h.click("d-dropdown");
    h.click("d-dropdown-cat-option");
    h.click("d-dropdown-bird-option");
    assert_eq!(h.node("d-dropdown").state.expanded, Some(true));
    assert_eq!(h.node("d-dropdown").value.as_deref(), Some("Cat, Bird"));
}

#[test]
fn disabled_dropdown_does_not_open() {
    let mut h = harness(Selection::<&str>::single(), |ui, sel| {
        ui.mineral(Dropdown::multi("d", "Pet", sel).items(animals()).disabled(true));
    });
    h.run();
    h.click("d-dropdown");
    assert_eq!(h.node("d-dropdown").state.expanded, Some(false));
    assert!(h.node("d-dropdown").state.disabled);
}

#[test]
fn select_binds_an_option_value() {
    let mut h = harness(None::<&str>, |ui, v| {
        ui.mineral(Select::optional("s", "Pet", v).items(animals()));
    });
    h.run();
    h.click("s-select");
    h.click("s-select-bird-option");
    assert_eq!(h.state().value, Some("bird"));
}

#[test]
fn combobox_hides_options_that_miss_the_typed_text() {
    let mut h = harness((Selection::<&str>::single(), String::new()), |ui, (sel, text)| {
        ui.mineral(Combobox::multi("c", "Pet", sel, text).items(animals()));
    });
    h.run();
    h.click("c-combobox");
    h.event(Event::Text("Bi".to_owned()));
    h.run();
    h.run();
    let options = h
        .tree()
        .nodes
        .iter()
        .filter(|n| n.role == egui_mineral_fluent::egui_mineral::semantic::Role::ListBoxOption)
        .count();
    assert_eq!(options, 1);
}

#[test]
fn combobox_chevron_toggles_the_list() {
    let mut h = harness((Selection::<&str>::single(), String::new()), |ui, (sel, text)| {
        ui.mineral(Combobox::multi("c", "Pet", sel, text).items(animals()));
    });
    h.run();
    assert_eq!(h.node("c-combobox-trailing").name, "Show options");
    h.click("c-combobox-trailing");
    h.run();
    assert_eq!(h.node("c-combobox").state.expanded, Some(true));
    h.click("c-combobox-trailing");
    h.run();
    assert_eq!(h.node("c-combobox").state.expanded, Some(false));
    h.click("c-combobox-trailing");
    h.press(Key::Escape);
    h.run();
    assert_eq!(h.node("c-combobox").state.expanded, Some(false), "Escape closes");
}

#[test]
fn combobox_filters_by_typed_text_and_picks() {
    let mut h = harness((Selection::<&str>::single(), String::new()), |ui, (sel, text)| {
        ui.mineral(Combobox::multi("c", "Pet", sel, text).items(animals()));
    });
    h.run();
    h.click("c-combobox");
    h.run();
    assert_eq!(h.node("c-combobox").state.expanded, Some(true));
    h.click("c-combobox-bird-option");
    assert_eq!(h.state().value.1, "Bird");
    assert!(h.state().value.0.is_selected(&"bird"));
}

#[test]
fn time_picker_lists_the_increment_and_picks_a_time() {
    let mut h = harness(None::<egui_mineral_fluent::egui_mineral::date::Time>, |ui, v| {
        ui.mineral(TimePicker::new("t", "Time", v).start_hour(9).end_hour(11).increment(30));
    });
    h.run();
    h.click("t-time-picker");
    h.run();
    let options = h
        .tree()
        .nodes
        .iter()
        .filter(|n| n.role == egui_mineral_fluent::egui_mineral::semantic::Role::ListBoxOption)
        .count();
    assert_eq!(options, 4);
    h.click("t-time-picker-09-30-00-option");
    let picked = h.state().value.expect("a time");
    assert_eq!((picked.hour(), picked.minute()), (9, 30));
}

fn swatches() -> Vec<(&'static str, Swatch)> {
    vec![
        ("a", Swatch::color("A", egui::Color32::RED)),
        ("b", Swatch::color("B", egui::Color32::GREEN)),
        ("c", Swatch::color("C", egui::Color32::BLUE).disabled(true)),
    ]
}

#[test]
fn swatch_picker_picks_by_click_and_skips_disabled() {
    let mut h = harness(None::<&str>, |ui, v| {
        SwatchPicker::optional("s", "Color", v).items(swatches()).show(ui);
    });
    h.run();
    h.click("s-b-swatch");
    assert_eq!(h.state().value, Some("b"));
    assert_eq!(h.node("s-b-swatch").state.checked, Some(Check::Checked));
    h.click("s-c-swatch");
    assert_eq!(h.state().value, Some("b"));
    assert!(h.node("s-c-swatch").state.disabled);
}

#[test]
fn swatch_picker_arrow_key_moves_the_selection() {
    let mut h = harness(Some("a"), |ui, v| {
        SwatchPicker::optional("s", "Color", v).items(swatches()).show(ui);
    });
    h.run();
    h.click("s-a-swatch");
    h.press(Key::ArrowRight);
    assert_eq!(h.state().value, Some("b"));
}

#[test]
fn color_picker_area_drag_sets_saturation_and_value_and_arrows_step_hue() {
    let mut h = harness(egui::ecolor::Hsva::new(0.5, 0.5, 0.5, 1.0), |ui, v| {
        ui.mineral(ColorPicker::new("c", "Color", v).alpha(true));
    });
    h.run();
    let area = h.rect("c-color-area");
    h.click_at(area.right_top());
    let v = h.state().value;
    assert!(v.s > 0.99 && v.v > 0.99, "{v:?}");
    h.click("c-hue-slider");
    h.press(Key::ArrowRight);
    let hue = h.state().value.h;
    assert!((hue - 0.51).abs() < 0.02, "{hue}");
    assert_eq!(
        h.node("c-alpha-slider").role,
        egui_mineral_fluent::egui_mineral::semantic::Role::Slider
    );
}

fn day(d: i8) -> Date {
    Date::new(2026, 11, d).expect("valid date")
}

fn calendar_harness<'a>() -> crate::support::Harness<'a, Option<Date>> {
    harness(None::<Date>, |ui, v| {
        ui.mineral(
            Calendar::new("c", "Day", v)
                .today(day(18))
                .first_weekday(Weekday::Monday),
        );
    })
}

#[test]
fn calendar_click_selects_a_day_and_arrows_move_the_focused_day() {
    let mut h = calendar_harness();
    h.run();
    h.click("c-calendar-2026-11-12-day");
    assert_eq!(h.state().value, Some(day(12)));
    let mut f = harness(None::<Date>, |ui, v| {
        ui.mineral(
            Calendar::new("c", "Day", v)
                .today(day(18))
                .first_weekday(Weekday::Monday)
                .autofocus(true),
        );
    });
    f.run();
    f.press(Key::ArrowRight);
    f.press(Key::ArrowDown);
    f.press(Key::Enter);
    assert_eq!(f.state().value, Some(day(26)));
    assert_eq!(h.node("c-calendar-2026-11-18-day").value.as_deref(), Some("today"));
}

#[test]
fn calendar_header_opens_the_month_and_year_pickers() {
    let mut h = calendar_harness();
    h.run();
    h.click("c-calendar-title");
    h.click("c-calendar-2-month");
    h.click("c-calendar-2026-03-15-day");
    assert_eq!(h.state().value, Some(Date::new(2026, 3, 15).expect("valid date")));
    h.click("c-calendar-title");
    h.click("c-calendar-title");
    h.click("c-calendar-4-year");
    h.click("c-calendar-0-month");
    h.click("c-calendar-2024-01-10-day");
    assert_eq!(h.state().value.map(Date::year), Some(2024));
}

#[test]
fn calendar_navigation_buttons_step_months_and_go_to_today_returns() {
    let mut h = calendar_harness();
    h.run();
    h.click("c-calendar-nav-1");
    h.click("c-calendar-2026-12-10-day");
    assert_eq!(h.state().value, Some(Date::new(2026, 12, 10).expect("valid date")));
    h.click("c-calendar-go-to-today");
    h.click("c-calendar-2026-11-03-day");
    assert_eq!(h.state().value, Some(day(3)));
}

#[test]
fn tag_picker_picks_removes_and_backspace_drops_the_last_tag() {
    let animals = || vec![("a", ListOption::new("Ant")), ("b", ListOption::new("Bee"))];
    let mut h = harness(
        (Selection::<&str>::multiple(), String::new()),
        move |ui, (sel, text)| {
            ui.mineral(TagPicker::new("t", "Pets", sel, text).items(animals()));
        },
    );
    h.run();
    h.click("t-tag-picker");
    let options = |h: &crate::support::Harness<'_, (Selection<&str>, String)>| {
        h.tree().nodes.iter().filter(|n| n.role == Role::ListBoxOption).count()
    };
    assert_eq!(options(&h), 2);
    h.click("t-tag-picker-a-option");
    assert!(h.state().value.0.is_selected(&"a"));
    h.click("t-tag-picker");
    assert_eq!(options(&h), 1, "selected options leave the list");
    h.click("t-tag-picker-b-option");
    assert_eq!(h.state().value.0.len(), 2);
    h.click("t-tag-picker-a-dismiss");
    assert!(!h.state().value.0.is_selected(&"a"));
    assert_eq!(h.state().value.0.len(), 1);
    h.click("t-tag-picker");
    h.press(Key::Backspace);
    assert!(
        h.state().value.0.is_empty(),
        "Backspace in the empty input removes the last tag"
    );
}

#[test]
fn date_picker_picks_from_the_calendar_and_parses_typed_text() {
    let mut h = harness(None::<Date>, |ui, v| {
        ui.mineral(
            DatePicker::new("d", "Date", v)
                .today(day(18))
                .first_weekday(Weekday::Monday),
        );
    });
    h.run();
    h.click("d-date-picker");
    h.event(Event::Text("11/5/2026".to_owned()));
    h.press(Key::Enter);
    assert_eq!(h.state().value, Some(day(5)));
    h.click("d-date-picker");
    h.click("d-date-picker-calendar-2026-11-12-day");
    assert_eq!(h.state().value, Some(day(12)));
    assert!(
        h.tree().nodes.iter().all(|n| n.role != Role::GridCell),
        "picking closes the calendar"
    );
}

#[test]
fn tag_picker_button_variant_opens_the_list_without_an_input() {
    let animals = || vec![("a", ListOption::new("Ant")), ("b", ListOption::new("Bee"))];
    let mut h = harness(
        (Selection::<&str>::multiple(), String::new()),
        move |ui, (sel, text)| {
            ui.mineral(
                TagPicker::new("t", "Pets", sel, text)
                    .items(animals())
                    .control(TagPickerControl::Button),
            );
        },
    );
    h.run();
    assert_eq!(h.node("t-tag-picker").role, Role::ComboBox);
    h.click("t-tag-picker");
    h.click("t-tag-picker-b-option");
    assert!(h.state().value.0.is_selected(&"b"));
    assert_eq!(h.state().value.1, "");
}

#[test]
fn salted_dropdown_option_keeps_its_key_and_picks_when_an_option_is_inserted_before() {
    let mut h = harness((Selection::<&str>::single(), false), |ui, (sel, before)| {
        let mut options = Vec::new();
        if *before {
            options.push(("Extra", ListOption::new("Extra")));
        }
        options.push(("dog", ListOption::new("Dog").salt("dog")));
        ui.mineral(Dropdown::multi("d", "Pet", sel).items(options));
    });
    h.run();
    h.state_mut().value.1 = true;
    h.run();
    h.click("d-dropdown");
    h.run();
    h.click("d-dropdown-dog-option");
    h.run();
    assert!(h.state().value.0.is_selected(&"dog"));
}

#[test]
fn form_blocks_an_empty_required_field_then_submits() {
    use egui_mineral_fluent::{
        egui_mineral::form::{Form, FormState},
        inputs::FormExt,
    };

    #[derive(Default, Form)]
    struct Signup {
        #[form(required, supporting = "Shown to others")]
        name: String,
    }

    let mut h = harness(
        (FormState::default(), Signup::default(), false),
        |ui, (state, value, submitted)| {
            *submitted |= Form::new("signup", value).state(state).show_all(ui).submitted;
        },
    );
    h.run();
    assert_eq!(h.node("signup-name-field-hint").name, "Shown to others");
    h.click("signup-submit-button");
    assert!(!h.state().value.2);
    assert_eq!(h.node("signup-name-field").role, Role::TextInput);
    assert_eq!(
        h.node("signup-name-field-validation-message").name,
        "This field is required"
    );
    "Ada".clone_into(&mut h.state_mut().value.1.name);
    h.run();
    h.click("signup-submit-button");
    assert!(h.state().value.2, "the value set from code submits");
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, egui_mineral::semantic::KeySalt, egui_mineral::form::Pick,
)]
enum Job {
    Dev,
    Pm,
}

const JOBS: [(Job, &str); 2] = [(Job::Dev, "Developer"), (Job::Pm, "PM")];

#[test]
fn form_renders_declared_fields_and_submits_their_values() {
    use egui_mineral_fluent::{
        egui_mineral::form::{Form, FormState},
        inputs::FormExt,
    };

    #[derive(Default, Form)]
    struct Signup {
        #[form(choices = JOBS)]
        role: Option<Job>,
        #[form(label = "Accept", required)]
        terms: bool,
    }

    let mut h = harness(
        (FormState::default(), Signup::default(), false),
        |ui, (state, value, submitted)| {
            *submitted |= Form::new("signup", value).state(state).show_all(ui).submitted;
        },
    );
    h.run();
    h.click("signup-submit-button");
    assert!(!h.state().value.2, "the unchecked required box blocks");
    h.click("signup-terms-checkbox");
    h.click("signup-role-dropdown");
    h.run();
    h.click("signup-role-dropdown-0-option");
    h.run();
    h.click("signup-submit-button");
    let (_, value, submitted) = &h.state().value;
    assert!(*submitted);
    assert_eq!((value.terms, value.role), (true, Some(Job::Dev)));
}

#[test]
fn form_renders_every_core_kind() {
    use egui_mineral::{
        date::Date,
        form::{Form, FormState, NumberRange},
        select::Selection,
    };
    use egui_mineral_fluent::inputs::FormExt;

    #[derive(Default, Form)]
    struct Kinds {
        #[form(label = "Name", supporting = "Full name", placeholder = "Ann")]
        name: String,
        #[form(label = "Bio", rows = 3)]
        bio: String,
        #[form(label = "Accept")]
        terms: bool,
        #[form(label = "Notify", kind = Switch, required)]
        notify: bool,
        #[form(label = "Role", choices = JOBS)]
        role: Option<Job>,
        #[form(label = "Roles", choices = JOBS)]
        roles: Selection<Job>,
        #[form(label = "Start", kind = Date)]
        start: Option<Date>,
        #[form(label = "Years", range = 0.0..=10.0)]
        years: u8,
        #[form(label = "Level", kind = Slider, range = 0.0..=10.0, check = NumberRange::at_least(5.0))]
        level: f32,
    }

    let mut h = harness((FormState::default(), Kinds::default()), |ui, (state, value)| {
        Form::new("k", value).state(state).show_all(ui);
    });
    h.run();
    for key in [
        "k-name-field",
        "k-bio-field",
        "k-terms-checkbox",
        "k-notify-switch",
        "k-role-dropdown",
        "k-roles-dropdown",
        "k-start-date-picker",
        "k-years-field",
        "k-level-slider",
    ] {
        assert!(h.rect(key).width() > 0.0, "{key} shown");
    }
    assert_eq!(h.node("k-name-field-hint").name, "Full name");
    // The submit button is below the harness screen.
    h.state_mut().value.0.request_submit();
    h.run();
    assert_eq!(
        h.node("k-notify-field-validation-message").name,
        "This field is required",
        "the switch shows its error"
    );
    assert_eq!(
        h.node("k-level-field-validation-message").name,
        "Enter a number of at least 5"
    );
}

#[test]
fn form_labels_fields_from_app_string_ids() {
    use egui_mineral::{
        form::{Form, FormState},
        i18n::{Args, Locale, Localizer},
    };
    use egui_mineral_fluent::inputs::FormExt;

    struct Table(Locale);

    impl Localizer for Table {
        fn locale(&self) -> &Locale {
            &self.0
        }

        fn message(&self, id: &str, _: &Args<'_>) -> Option<String> {
            match id {
                "Label.Trip.StartDate" => Some("Departure".to_owned()),
                "Help.Trip.StartDate" => Some("Local time".to_owned()),
                "Label.Trip.Notify" => Some("Remind me".to_owned()),
                _ => None,
            }
        }
    }

    #[derive(Default, Form)]
    #[form(ids = "Label.{Type}.{Field}", help_ids = "Help.{Type}.{Field}")]
    struct Trip {
        start_date: String,
        notify: bool,
    }

    let mut h = harness((FormState::default(), Trip::default()), |ui, (state, value)| {
        if ui.i18n().localizer().is_none() {
            ui.i18n().set_localizer(Table(ui.i18n().locale())).expect("localizer");
        }
        Form::new("k", value).state(state).show_all(ui);
    });
    h.run();
    assert_eq!(h.node("k-start-date-field-hint").name, "Local time");
    assert_eq!(h.node("k-start-date-field").name, "Departure");
    assert_eq!(h.node("k-notify-checkbox").name, "Remind me");
    assert!(
        h.tree().find_key("k-notify-field-hint").is_none(),
        "a missing help id hides the line"
    );
}

#[test]
fn form_number_field_binds_integers_and_validates_them() {
    use egui_mineral_fluent::{
        egui_mineral::form::{Form, FormState, NumberRange},
        inputs::FormExt,
    };

    #[derive(Default, Form)]
    struct Exp {
        #[form(range = 0.0..=10.0, check = NumberRange::at_most(1.0))]
        years: u8,
    }

    let mut h = harness(
        (FormState::default(), Exp::default(), false),
        |ui, (state, value, submitted)| {
            *submitted |= Form::new("f", value).state(state).show_all(ui).submitted;
        },
    );
    h.click("f-years-field");
    h.press(Key::ArrowUp);
    h.press(Key::ArrowUp);
    h.click("f-submit-button");
    let (state, value, submitted) = &h.state().value;
    assert_eq!(value.years, 2, "whole steps on a u8");
    assert!(!submitted, "above the validator's max");
    assert!(state.field(Exp::KEYS.years).and_then(|f| f.error()).is_some());
}

fn plugin_form() -> egui_mineral::form::DynSchema {
    use egui_mineral::{
        form::{DynCell, DynField, DynSchema, FieldSpec},
        range::RangeModel,
    };

    let jobs = [("dev".to_owned(), "Developer"), ("pm".to_owned(), "PM")];
    DynSchema::new([
        DynField::new("name", DynCell::text(FieldSpec::new("Name")).required()),
        DynField::new("terms", DynCell::checkbox(FieldSpec::new("Accept"))),
        DynField::new("notify", DynCell::switch(FieldSpec::new("Notify"))),
        DynField::new("role", DynCell::pick(FieldSpec::new("Role").choices(jobs.clone()))),
        DynField::new("roles", DynCell::multi_pick(FieldSpec::new("Roles").choices(jobs))),
        DynField::new("start", DynCell::date(FieldSpec::new("Start"))),
        DynField::new(
            "level",
            DynCell::slider(FieldSpec::new("Level").range(RangeModel::new(0.0, 10.0))),
        ),
        DynField::new("count", DynCell::number(FieldSpec::new("Count"))),
    ])
}

fn set_name(values: &mut egui_mineral::form::DynValues, name: &str) {
    values.set("name", egui_mineral::form::DynValue::Text(name.into()));
}

#[test]
fn dynamic_form_renders_every_kind_and_submits() {
    use egui_mineral::form::{DynForm, DynValue, DynValues, Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    let mut h = harness(
        (FormState::default(), DynValues::default(), false),
        |ui, (state, values, submitted)| {
            let schema = plugin_form();
            let mut form = DynForm::new(&schema, values);
            *submitted |= Form::new("p", &mut form).state(state).show_all(ui).submitted;
        },
    );
    h.run();
    for key in [
        "p-name-field",
        "p-terms-checkbox",
        "p-notify-switch",
        "p-role-dropdown",
        "p-roles-dropdown",
        "p-start-date-picker",
        "p-level-slider",
        "p-count-field",
    ] {
        assert!(h.rect(key).width() > 0.0, "{key} shown");
    }
    h.click("p-submit-button");
    assert!(!h.state().value.2, "the blank required name blocks");
    h.click("p-role-dropdown");
    h.run();
    h.click("p-role-dropdown-0-option");
    set_name(&mut h.state_mut().value.1, "Ann");
    h.run();
    h.click("p-submit-button");
    let (_, value, submitted) = &h.state().value;
    assert!(*submitted);
    assert_eq!(value.get("role"), Some(&DynValue::Pick(Some("dev".into()))));
}

#[derive(Default, egui_mineral::form::Form)]
struct Inspector {
    #[form(label = "Name", commit_on_submit)]
    name: String,
    #[form(label = "Visible")]
    visible: bool,
    #[form(label = "Glow", kind = Switch, enabled_if = self.lit())]
    glow: bool,
    #[form(label = "Note")]
    note: String,
}

impl Inspector {
    fn lit(&self) -> bool {
        self.visible
    }
}

type Live = (
    egui_mineral::form::FormState,
    Inspector,
    Vec<egui_mineral::form::FieldPath>,
    Vec<InspectorEdit>,
);

#[test]
fn form_reports_typed_text_pending_until_committed() {
    use egui_mineral::form::{Form, FormState, Pending};
    use egui_mineral_fluent::inputs::FormExt;

    type App = (
        FormState,
        Inspector,
        Option<Pending<InspectorEdit>>,
        Vec<InspectorEdit>,
        bool,
    );
    let mut h = harness(App::default(), |ui, (state, value, pending, edits, commit)| {
        if std::mem::take(commit) {
            egui_mineral::edit::commit_pending(ui.ctx());
        }
        let r = Form::new("f", value).state(state).submit_control(false).show(ui, |f| {
            f.show(Inspector::KEYS.name);
        });
        *pending = r.pending;
        edits.extend(r.edits);
    });
    h.run();
    h.click("f-name-field");
    h.event(Event::Text("ab".into()));
    h.run();
    assert_eq!(
        h.state().value.2,
        Some(Pending {
            path: Inspector::KEYS.name.into(),
            edit: Some(InspectorEdit::Name("ab".into())),
        }),
        "the draft is pending as the edit its commit would report"
    );
    h.state_mut().value.4 = true;
    h.run();
    let (_, value, pending, edits, _) = &h.state().value;
    assert_eq!(value.name, "ab", "commit_pending writes the draft in the next show");
    assert_eq!(edits, &[InspectorEdit::Name("ab".into())]);
    assert_eq!(*pending, None);
}

#[test]
fn form_applies_edits_live_with_mixed_disabled_and_sections() {
    use egui_mineral::form::Form;
    use egui_mineral_fluent::inputs::FormExt;

    let mut h = harness(Live::default(), |ui, (state, value, mixed, edits)| {
        let r = Form::new("f", value)
            .state(state)
            .mixed(mixed)
            .submit_control(false)
            .show(ui, |f| {
                f.show(Inspector::KEYS.name);
                f.show(Inspector::KEYS.visible);
                f.show(Inspector::KEYS.glow);
                f.section("advanced", "Advanced");
                f.rest();
            });
        edits.extend(r.edits);
    });
    h.state_mut().value.1.name = "kept".into();
    h.state_mut().value.2 = vec![Inspector::KEYS.name.into(), Inspector::KEYS.visible.into()];
    h.run();
    assert!(h.tree().find_key("f-submit-button").is_none(), "no submit control");
    assert_eq!(
        h.node("f-name-field").value.as_deref(),
        Some(""),
        "mixed text shows blank"
    );
    assert_eq!(h.node("f-visible-checkbox").state.checked, Some(Check::Mixed));
    assert!(h.node("f-glow-switch").state.disabled, "enabled_if is false");
    assert!(
        h.tree().nodes.iter().any(|n| n.name == "Advanced"),
        "the section heads the note"
    );

    h.state_mut().value.1.name.clear();
    h.state_mut().value.2.clear();
    h.click("f-name-field");
    h.event(Event::Text("ab".into()));
    h.run();
    assert_eq!(h.state().value.1.name, "", "the draft waits for Enter");
    assert_eq!(h.state().value.3, []);
    h.press(Key::Enter);
    let (_, value, _, edits) = &h.state().value;
    assert_eq!(value.name, "ab");
    assert_eq!(edits, &[InspectorEdit::Name("ab".into())], "one edit per commit");
}

#[test]
fn form_number_options_reach_the_spin_button() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Probe {
        #[form(kind = Number, range = 0.0..=10.0, step = 0.5, suffix = "mm")]
        size: Option<f64>,
    }

    let mut h = harness((FormState::default(), Probe::default()), |ui, (state, value)| {
        Form::new("f", value).state(state).show_all(ui);
    });
    h.click("f-size-field");
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.1.size, Some(0.0), "a step from blank lands nearest 0");
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.1.size, Some(0.5), "steps follow the step option");
}

#[test]
fn form_number_increment_and_scrub_reach_the_spin_button() {
    use egui_mineral::{
        form::{Form, FormState},
        range::ScrubRate,
    };
    use egui_mineral_fluent::inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Probe {
        #[form(range = 0.0..=100.0, step = 1.0, increment = 5.0, scrub = ScrubRate::Pixels(10.0))]
        count: f64,
    }

    let mut h = harness((FormState::default(), Probe::default()), |ui, (state, value)| {
        Form::new("f", value).state(state).show_all(ui);
    });
    h.run();
    let from = h.rect("f-count-field").left_center() + egui::vec2(12.0, 0.0);
    h.hover_at(from);
    h.drag_at(from);
    for dx in [10.0, 20.0, 40.0] {
        h.hover_at(from + egui::vec2(dx, 0.0));
    }
    h.drop_at(from + egui::vec2(40.0, 0.0));
    h.run();
    assert_eq!(h.state().value.1.count, 20.0, "40 points at 10 per increment of 5");
    h.click("f-count-field");
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.1.count, 25.0, "an arrow moves one increment");
}

#[test]
fn form_field_ids_focus_the_field_widget() {
    use egui_mineral::form::{Form, FormState};

    #[derive(Default, egui_mineral::form::Form)]
    struct Login {
        user: String,
        note: String,
    }

    // (state, value, focus request, ids from inside and outside the pass)
    type S = (FormState, Login, bool, Option<egui::Id>, Option<egui::Id>);
    let mut h = harness(S::default(), |ui, (state, value, focus, inner, outer)| {
        if *focus && let Some(id) = *outer {
            ui.ctx().memory_mut(|m| m.request_focus(id));
            *focus = false;
        }
        let r = Form::new("f", value).state(state).show_with(ui, |f| {
            f.rest();
            f.field_id(Login::KEYS.user)
        });
        *inner = r.inner;
        *outer = r.field_id(Login::KEYS.note);
    });
    h.run();
    let (.., inner, outer) = &h.state().value;
    assert!(inner.is_some() && outer.is_some(), "shown fields have ids");
    assert_ne!(inner, outer);
    h.state_mut().value.2 = true;
    h.run();
    h.event(Event::Text("hi".into()));
    h.run();
    assert_eq!(h.state().value.1.note, "hi", "the id focuses the input");
}

#[test]
fn form_context_drives_show_if_and_enabled_if() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    struct Role {
        admin: bool,
    }

    #[derive(Default, egui_mineral::form::Form)]
    #[form(context = Role)]
    struct Account {
        name: String,
        #[form(show_if = context.admin)]
        quota: String,
        #[form(kind = Switch, enabled_if = context.admin)]
        glow: bool,
    }

    let mut h = harness(
        (FormState::default(), Account::default(), Role { admin: false }),
        |ui, (state, value, role)| {
            Form::with_context("f", value, role).state(state).show_all(ui);
        },
    );
    h.run();
    assert!(h.tree().find_key("f-quota-field").is_none(), "hidden without the role");
    assert!(h.node("f-glow-switch").state.disabled, "disabled without the role");
    h.state_mut().value.2.admin = true;
    h.run();
    assert!(h.tree().find_key("f-quota-field").is_some(), "shown for an admin");
    assert!(!h.node("f-glow-switch").state.disabled, "enabled for an admin");
}

#[test]
fn form_sections_head_the_first_field_shown() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Settings {
        name: String,
        #[form(section = "Advanced", show_if = !self.name.is_empty())]
        note: String,
        dpi: String,
        #[form(section = "Danger", show_if = !self.name.is_empty())]
        wipe: String,
    }

    // (state, value, filter text)
    let mut h = harness(
        (FormState::default(), Settings::default(), String::new()),
        |ui, (state, value, filter)| {
            Form::new("f", value).state(state).show(ui, |f| {
                if filter.is_empty() {
                    f.rest();
                } else {
                    #[expect(
                        clippy::redundant_closure_for_method_calls,
                        reason = "the method path is not general over the `FormUi` lifetimes"
                    )]
                    f.filtered(&mut |label: &str| label.contains(filter.as_str()), |f| f.rest());
                }
            });
        },
    );
    h.run();
    assert!(h.tree().find_key("f-note-field").is_none());
    assert!(
        h.rect("f-note-section").bottom() <= h.rect("f-dpi-field").top(),
        "a hidden opening field leaves the heading to the next one"
    );
    assert!(
        h.tree().find_key("f-wipe-section").is_none(),
        "no field of the section is shown"
    );
    h.state_mut().value.1.name = "a".into();
    h.run();
    assert!(h.rect("f-note-section").bottom() <= h.rect("f-note-field").top());
    assert!(h.tree().find_key("f-wipe-section").is_some(), "shown with its field");
    h.state_mut().value.2 = "Dpi".into();
    h.run();
    assert!(h.tree().find_key("f-note-field").is_none());
    assert!(
        h.rect("f-note-section").bottom() <= h.rect("f-dpi-field").top(),
        "a filter keeps the heading of a matching field"
    );
    assert!(h.tree().find_key("f-wipe-section").is_none());
}

#[test]
fn form_enabled_greys_out_a_group() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Coating {
        name: String,
        note: String,
        #[form(kind = Switch)]
        glow: bool,
    }

    // (state, value, group enabled)
    let mut h = harness(
        (FormState::default(), Coating::default(), false),
        |ui, (state, value, enabled)| {
            Form::new("f", value).state(state).show(ui, |f| {
                f.show(Coating::KEYS.name);
                f.enabled(*enabled, egui_mineral::form::FormUi::rest);
            });
        },
    );
    h.run();
    assert!(!h.node("f-name-field").state.disabled, "outside the group");
    assert!(h.node("f-note-field").state.disabled);
    assert!(h.node("f-glow-switch").state.disabled);
    h.click("f-glow-switch");
    assert!(!h.state().value.1.glow, "a disabled group takes no input");
    h.state_mut().value.2 = true;
    h.run();
    assert!(!h.node("f-glow-switch").state.disabled);
}

#[test]
fn form_context_reaches_spec_expressions() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    struct Export {
        unit: &'static str,
    }

    #[derive(Default, egui_mineral::form::Form)]
    #[form(context = Export)]
    struct Size {
        #[form(label = format!("Width ({})", context.unit))]
        width: String,
    }

    let mut h = harness(
        (FormState::default(), Size::default(), Export { unit: "mm" }),
        |ui, (state, value, export)| {
            Form::with_context("f", value, export).state(state).show_all(ui);
        },
    );
    h.run();
    assert_eq!(h.node("f-width-field").name, "Width (mm)");
    h.state_mut().value.2.unit = "in";
    h.run();
    assert_eq!(h.node("f-width-field").name, "Width (in)");
}

#[derive(Default, egui_mineral::form::Form)]
struct Stops {
    #[form(list, key = Stop::id)]
    stops: Vec<Stop>,
}

#[derive(PartialEq, Debug, Clone, Default, egui_mineral::form::Form)]
struct Stop {
    #[form(skip)]
    id: u32,
    name: String,
}

impl Stop {
    fn id(&self) -> u32 {
        self.id
    }
}

#[test]
fn a_keyed_list_sorted_on_every_edit_keeps_focus_on_the_edited_item() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    let stop = |id, name: &str| Stop { id, name: name.into() };
    let start = Stops {
        stops: vec![stop(1, "aaa"), stop(2, "bb"), stop(3, "c")],
    };
    let mut h = harness((FormState::default(), start), |ui, (state, value)| {
        let _: egui_mineral::form::FormResponse<Stops> =
            Form::new("s", value).state(state).submit_control(false).show(ui, |f| {
                f.list(Stops::KEYS.stops, |f, _| f.rest());
            });
        // Longest name first: typing moves the edited item.
        value
            .stops
            .sort_by(|a, b| b.name.len().cmp(&a.name.len()).then(a.name.cmp(&b.name)));
    });
    h.run();
    h.click("s-stops-2-name-field");
    h.event(Event::Text("xyz".into()));
    h.run();
    let names = |h: &crate::support::Harness<'_, (FormState, Stops)>| -> Vec<(u32, String)> {
        h.state().value.1.stops.iter().map(|s| (s.id, s.name.clone())).collect()
    };
    assert_eq!(names(&h)[0], (3, "cxyz".into()), "the edited item moved first");
    h.event(Event::Text("w".into()));
    h.run();
    assert_eq!(
        names(&h),
        [(3, "cxyzw".into()), (1, "aaa".into()), (2, "bb".into())],
        "typing follows the item, not its old position"
    );
}

#[derive(Default, egui_mineral::form::Form)]
struct Tool {
    #[form(label = "Reset")]
    reset: egui_mineral::form::Action,
}

#[test]
fn an_action_field_is_a_button_whose_click_is_a_typed_edit() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    type App = (FormState, Tool, Vec<ToolEdit>);
    let mut h = harness(App::default(), |ui, (state, value, edits)| {
        let r = Form::new("t", value).state(state).submit_control(false).show_all(ui);
        edits.extend(r.edits);
    });
    h.run();
    h.click("t-reset-button");
    assert_eq!(h.state().value.2, [ToolEdit::Reset]);
    assert!(!h.state().value.0.is_dirty(), "a click leaves the form clean");
}

#[derive(egui_mineral::form::Form)]
struct Profile {
    #[form(label = "Nick")]
    nick: Option<String>,
    #[form(label = "Role", choices = JOBS)]
    role: Job,
}

#[test]
fn a_required_pick_holds_its_value_and_empty_optional_text_is_none() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_fluent::inputs::FormExt;

    let value = Profile {
        nick: Some("x".into()),
        role: Job::Pm,
    };
    let mut h = harness((FormState::default(), value), |ui, (state, value)| {
        Form::new("p", value).state(state).submit_control(false).show_all(ui);
    });
    h.press(Key::Tab);
    h.press(Key::Backspace);
    h.run();
    assert_eq!(h.state().value.1.nick, None, "cleared text is None");
    h.event(Event::Text("ann".into()));
    h.run();
    assert_eq!(h.state().value.1.nick.as_deref(), Some("ann"));
    h.click("p-role-dropdown");
    h.run();
    h.click("p-role-dropdown-0-option");
    h.run();
    assert_eq!(h.state().value.1.role, Job::Dev);
}

#[derive(PartialEq, Debug, Clone, Default, egui_mineral::form::Form)]
struct Step {
    #[form(label = "Step")]
    name: String,
}

#[derive(Default, egui_mineral::form::Form)]
struct Recipe {
    #[form(list)]
    steps: Vec<Step>,
}

#[test]
fn list_items_reorder_by_drag_and_lists_take_whole_and_added_items() {
    use egui_mineral::form::{Form, FormState, ListControls, ListEdit};

    type App = (FormState, Recipe, Vec<RecipeEdit>, bool);
    let steps = ["a", "b", "c"].map(|n| Step { name: n.into() }).to_vec();
    let value = Recipe { steps };
    let mut h = harness(
        (FormState::default(), value, Vec::new(), false),
        |ui, (state, value, edits, reset): &mut App| {
            let reset = std::mem::take(reset);
            let r = Form::new("r", value)
                .state(state)
                .submit_control(false)
                .show_with(ui, |f| {
                    let controls = ListControls::new().drag(true);
                    f.list_with(Recipe::KEYS.steps, controls, |f, _| f.rest());
                    f.list_add(Recipe::KEYS.steps, "Add step", Step::default);
                    if reset {
                        f.set_list(Recipe::KEYS.steps, Vec::new());
                    }
                });
            edits.extend(r.edits);
        },
    );
    h.run();
    let handle = h.rect("r-steps-0-drag-button").center();
    let below = h.rect("r-steps-2-drag-button").bottom() + 8.0;
    let pointer = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(Event::PointerMoved(handle));
    h.event(pointer(handle, true));
    for y in [handle.y + 10.0, below] {
        h.event(Event::PointerMoved(egui::pos2(handle.x, y)));
    }
    h.event(pointer(egui::pos2(handle.x, below), false));
    h.run();
    let names: Vec<_> = h.state().value.1.steps.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["b", "c", "a"], "dropped after the last item");
    assert!(
        h.state()
            .value
            .2
            .contains(&RecipeEdit::Steps(ListEdit::Moved { from: 0, to: 2 }))
    );
    h.click("r-steps-add-button");
    assert_eq!(h.state().value.1.steps.len(), 4);
    h.state_mut().value.3 = true;
    h.run();
    assert!(
        h.state()
            .value
            .2
            .iter()
            .any(|e| matches!(e, RecipeEdit::Steps(ListEdit::Replaced(steps)) if steps.is_empty()))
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

#[derive(Default, egui_mineral::form::Form)]
struct Layout {
    #[form(label = "Align", choices = [
        (foreign::Align::Start, egui_mineral::form::Label::Message("align-start")),
        (foreign::Align::End, egui_mineral::form::Label::Message("align-end")),
    ])]
    align: foreign::Align,
}

#[test]
fn a_value_with_no_mineral_impls_is_a_pick_keyed_by_its_label_ids() {
    use egui_mineral_fluent::inputs::FormExt;
    let mut h = harness(
        (Layout::default(), Vec::new()),
        |ui, (l, edits): &mut (Layout, Vec<LayoutEdit>)| {
            edits.extend(egui_mineral::form::Form::new("f", l).show_all(ui).edits);
        },
    );
    h.run();
    h.click("f-align-dropdown");
    h.run();
    h.click("f-align-dropdown-align-end-option");
    h.run();
    assert_eq!(h.state().value.0.align, foreign::Align::End);
    assert_eq!(
        h.state().value.1,
        [LayoutEdit::Align(foreign::Align::End)],
        "the edit carries the value"
    );
}

#[derive(Default, egui_mineral::form::Form)]
struct Spacing {
    #[form(label = "Gap", range = 0.0..=50.0, commit_on_submit)]
    gap: f64,
    #[form(label = "Margin", range = 0.0..=50.0, commit_on_submit)]
    margin: Option<u8>,
}

#[test]
fn form_reports_typed_numbers_pending_as_typed_drafts() {
    use egui_mineral::form::{Form, Pending};
    use egui_mineral_fluent::inputs::FormExt;

    let mut h = harness(
        (Spacing::default(), None),
        |ui, (value, pending): &mut (Spacing, Option<Pending<SpacingEdit>>)| {
            *pending = Form::new("f", value).show_all(ui).pending;
        },
    );
    h.run();
    h.click("f-gap-field");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(Event::Text("12".into()));
    h.run();
    let edit = h.state().value.1.clone().and_then(|p| p.edit);
    assert_eq!(edit, Some(SpacingEdit::Gap(12.0)));
    assert_eq!(h.state().value.0.gap, 0.0, "not applied");

    h.key_press(egui::Key::Enter);
    h.click("f-margin-field");
    h.event(Event::Text("7".into()));
    h.run();
    let edit = h.state().value.1.clone().and_then(|p| p.edit);
    assert_eq!(edit, Some(SpacingEdit::Margin(Some(7))));
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum LineSpacing {
    Single,
    #[default]
    OneHalf,
    Double,
}

#[derive(Default, egui_mineral::form::Form)]
struct Paragraph {
    #[form(label = "Spacing", kind = Steps, choices = [
        (LineSpacing::Single, "Single"),
        (LineSpacing::OneHalf, "1.5"),
        (LineSpacing::Double, "Double"),
    ])]
    spacing: LineSpacing,
}

#[test]
fn a_steps_field_steps_through_its_choices_and_takes_a_typed_label() {
    use egui_mineral_fluent::inputs::FormExt;

    let mut h = harness(
        (Paragraph::default(), Vec::new()),
        |ui, (p, edits): &mut (Paragraph, Vec<ParagraphEdit>)| {
            edits.extend(egui_mineral::form::Form::new("f", p).show_all(ui).edits);
        },
    );
    h.run();
    assert_eq!(h.node("f-spacing-field").value.as_deref(), Some("1.5"));
    // Fluent shows its spin buttons on focus.
    h.click("f-spacing-field");
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.0.spacing, LineSpacing::Double);
    assert_eq!(h.state().value.1, [ParagraphEdit::Spacing(LineSpacing::Double)]);
    h.press(Key::ArrowUp);
    assert_eq!(h.state().value.0.spacing, LineSpacing::Double, "the last choice holds");

    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.event(Event::Text("single".into()));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(
        h.state().value.0.spacing,
        LineSpacing::Single,
        "a typed label picks its choice"
    );
}
