use egui::Key;
use egui_mineral_material::{
    extras::{Combobox, ComboboxOutput, InlineEdit, InlineEditOutput, OtpField, TagsField, TagsFieldOutput},
    navigation::SearchBar,
};

use crate::support::{Harness, MineralHarness, SCREEN, harness};

const FRUIT: [&str; 3] = ["Apple", "Apricot", "Banana"];

#[test]
fn combobox_filters_and_reports_the_picked_option() {
    let mut h = harness(SCREEN, (String::new(), Vec::new(), None), |ui, (text, seen, bound)| {
        let r = ui.mineral(Combobox::optional("fruit", "Fruit", bound, text).items(FRUIT.into_iter().enumerate()));
        seen.push(r.output().clone());
    });
    h.press(Key::Tab);
    h.type_text("Apr");
    h.press(Key::ArrowDown);
    h.state_mut().value.1.clear();
    h.press(Key::Enter);
    let picks: Vec<_> = h.state().value.1.iter().filter_map(|o| o.selected).collect();
    assert_eq!(picks, [1], "the only match is the option at index 1");
    assert_eq!((h.state().value.0.as_str(), h.state().value.2), ("Apricot", Some(1)));
}

#[test]
fn free_text_combobox_reports_a_created_entry() {
    let mut h = harness(
        SCREEN,
        (String::new(), ComboboxOutput::default(), None),
        |ui, (text, seen, bound)| {
            let r = ui.mineral(
                Combobox::optional("fruit", "Fruit", bound, text)
                    .items(FRUIT.into_iter().enumerate())
                    .free_text(true),
            );
            seen.selected = seen.selected.or(r.output().selected);
            seen.created = seen.created.take().or_else(|| r.output().created.clone());
        },
    );
    h.press(Key::Tab);
    h.type_text("Kiwi");
    h.press(Key::Enter);
    let (_, seen, bound) = &h.state().value;
    assert_eq!(
        (seen.selected, seen.created.as_deref(), *bound),
        (None, Some("Kiwi"), None)
    );
}

#[test]
fn otp_field_completes_once_every_cell_is_filled() {
    let mut h = harness(SCREEN, (String::new(), 0), |ui, (code, completed)| {
        let r = ui.mineral(OtpField::new("otp", "Code", 4, code));
        *completed += usize::from(r.output().completed);
    });
    h.press(Key::Tab);
    h.type_text("123");
    assert_eq!(h.state().value, ("123".to_owned(), 0), "three of four cells");
    h.type_text("4");
    assert_eq!(h.state().value, ("1234".to_owned(), 1), "completes once");
}

#[test]
fn tags_field_reports_added_and_removed_tags() {
    let mut h = harness(SCREEN, (Vec::new(), TagsFieldOutput::default()), |ui, (tags, seen)| {
        let r = ui.mineral(TagsField::new("tags", "Tags", tags));
        seen.added.extend(r.output().added.iter().cloned());
        seen.removed.extend(r.output().removed.iter().cloned());
    });
    h.press(Key::Tab);
    h.type_text("red,");
    h.type_text("blue");
    h.press(Key::Enter);
    assert_eq!(h.state().value.0, ["red", "blue"]);
    let field = h.widget("tags-tags");
    h.ctx.memory_mut(|m| m.request_focus(field));
    h.press(Key::Backspace);
    let (tags, seen) = &h.state().value;
    assert_eq!(tags, &["red"]);
    assert_eq!(seen.added, ["red", "blue"]);
    assert_eq!(seen.removed, ["blue"]);
}

#[test]
fn inline_edit_submits_on_enter_and_reverts_on_escape() {
    let mut h = harness(
        SCREEN,
        ("Draft".to_owned(), InlineEditOutput::default()),
        |ui, (value, seen)| {
            let r = ui.mineral(InlineEdit::new("title", "Title", value));
            seen.submitted |= r.output().submitted;
            seen.cancelled |= r.output().cancelled;
        },
    );
    let start = |h: &mut Harness<'_, (String, InlineEditOutput)>| {
        h.state_mut().value.1 = InlineEditOutput::default();
        h.press(Key::Tab);
        h.press(Key::Enter);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.type_text("Final");
    };
    start(&mut h);
    h.press(Key::Enter);
    let (value, seen) = &h.state().value;
    assert_eq!((value.as_str(), seen.submitted, seen.cancelled), ("Final", true, false));
    start(&mut h);
    h.press(Key::Escape);
    let (value, seen) = &h.state().value;
    assert_eq!(
        (value.as_str(), seen.submitted, seen.cancelled),
        ("Final", false, true),
        "Escape reverts"
    );
}

#[test]
fn inline_edit_binding_opens_the_editor_with_the_text_selected() {
    let mut h = harness(SCREEN, ("Draft".to_owned(), false), |ui, (value, editing)| {
        ui.mineral(InlineEdit::new("title", "Title", value).editing(editing));
    });
    h.state_mut().value.1 = true;
    h.run();
    h.type_text("Final");
    assert!(h.state().value.1, "still editing");
    h.press(Key::Enter);
    assert_eq!(
        h.state().value,
        ("Final".to_owned(), false),
        "typing replaced the selection"
    );
    h.press(Key::Tab);
    h.press(Key::Enter);
    assert!(h.state().value.1, "the widget reports its own activation");
    h.state_mut().value.1 = false;
    h.run();
    assert!(
        h.tree().find_key("title-field").is_none(),
        "clearing the binding closes the editor"
    );
}

#[test]
fn search_bar_reports_submit_on_enter() {
    let mut h = harness(SCREEN, (String::new(), false), |ui, (query, submitted)| {
        *submitted |= ui.mineral(SearchBar::new("search", "Search", query)).output().submitted;
    });
    h.press(Key::Tab);
    h.type_text("rust");
    assert_eq!(h.state().value, ("rust".to_owned(), false));
    h.press(Key::Enter);
    assert_eq!(h.state().value, ("rust".to_owned(), true));
}

#[test]
fn combobox_toggle_opens_every_option_from_cold() {
    let mut h = harness(SCREEN, (String::new(), None, None), |ui, (text, picked, bound)| {
        let r = ui.mineral(Combobox::optional("fruit", "Fruit", bound, text).items(FRUIT.into_iter().enumerate()));
        *picked = picked.or(r.output().selected);
    });
    let key_of = |h: &Harness<'_, (String, Option<usize>, Option<usize>)>, name: &str| {
        h.tree()
            .nodes
            .iter()
            .find(|n| n.name == name)
            .map(|n| n.id.key().to_owned())
    };
    let toggle = key_of(&h, "Show options").expect("a named toggle");
    h.click(&toggle);
    h.run();
    for name in FRUIT {
        assert!(key_of(&h, name).is_some(), "{name} is listed");
    }
    let banana = key_of(&h, "Banana").expect("an option row");
    h.click(&banana);
    assert_eq!(
        h.state().value,
        ("Banana".to_owned(), Some(2), Some(2)),
        "a row click picks"
    );

    h.state_mut().value = (String::new(), None, None);
    h.run();
    h.click(&toggle);
    h.press(Key::Enter);
    assert_eq!(h.state().value.1, Some(0), "the toggle opens on the first row");
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, egui_mineral::semantic::KeySalt, egui_mineral::form::Pick,
)]
enum Role {
    Dev,
    Pm,
}

const ROLES: [(Role, &str); 2] = [(Role::Dev, "Developer"), (Role::Pm, "PM")];

#[test]
fn form_renders_declared_fields_and_submits_their_values() {
    use egui_mineral_material::{
        egui_mineral::form::{Form, FormState},
        text_inputs::FormExt,
    };

    #[derive(Default, Form)]
    struct Signup {
        #[form(choices = ROLES)]
        role: Option<Role>,
        #[form(label = "Accept", required)]
        terms: bool,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Signup::default(), false),
        |ui, (state, value, submitted)| {
            *submitted |= Form::new("signup", value).state(state).show_all(ui).submitted;
        },
    );
    h.click("signup-submit-button");
    assert!(!h.state().value.2, "the unchecked required box blocks");
    h.click("signup-terms-checkbox");
    h.click("signup-role-select");
    h.run();
    h.click("signup-role-select-0-option");
    h.run();
    h.click("signup-submit-button");
    let (_, value, submitted) = &h.state().value;
    assert!(*submitted);
    assert_eq!((value.terms, value.role), (true, Some(Role::Dev)));
}

#[test]
fn form_renders_every_core_kind() {
    use egui_mineral::{date::Date, form::Form, select::Selection};
    use egui_mineral_material::{egui_mineral::form::FormState, text_inputs::FormExt};

    #[derive(Default, Form)]
    struct Kinds {
        #[form(label = "Name", supporting = "Full name", placeholder = "Ann")]
        name: String,
        #[form(label = "Accept")]
        terms: bool,
        #[form(label = "Notify", kind = Switch, supporting = "By mail")]
        notify: bool,
        #[form(label = "Role", choices = ROLES)]
        role: Option<Role>,
        #[form(label = "Roles", choices = ROLES)]
        roles: Selection<Role>,
        #[form(label = "Start", kind = Date)]
        start: Option<Date>,
        #[form(label = "Level", kind = Slider, range = 0.0..=10.0)]
        level: f32,
    }

    let (mut state, mut value) = (FormState::default(), Kinds::default());
    let p = crate::support::render_on(SCREEN, |ui| {
        Form::new("k", &mut value).state(&mut state).show_all(ui);
    });
    for key in [
        "k-name-field",
        "k-terms-checkbox",
        "k-notify-switch",
        "k-role-select",
        "k-roles-select",
        "k-level-slider",
    ] {
        assert!(p.rect(key).width() > 0.0, "{key} shown");
    }
    for text in ["Start", "Full name", "By mail"] {
        assert!(p.text(text).width() > 0.0, "{text} painted");
    }
}

#[test]
fn form_labels_fields_from_app_string_ids() {
    use egui_mineral::{
        form::{Form, FormState},
        i18n::{Args, Locale, Localizer},
    };
    use egui_mineral_material::text_inputs::FormExt;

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

    let (mut state, mut value) = (FormState::default(), Trip::default());
    let p = crate::support::render_on(SCREEN, |ui| {
        if ui.i18n().localizer().is_none() {
            ui.i18n().set_localizer(Table(ui.i18n().locale())).expect("localizer");
        }
        Form::new("k", &mut value).state(&mut state).show_all(ui);
    });
    for text in ["Departure", "Local time", "Remind me"] {
        assert!(p.text(text).width() > 0.0, "{text} painted");
    }
    let texts: Vec<_> = p
        .shapes()
        .filter_map(|s| match s {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(
        !texts.iter().any(|t| t.starts_with("Help.")),
        "a missing help id hides the line: {texts:?}"
    );
}

#[test]
fn form_switch_and_slider_show_errors_below() {
    use egui_mineral::form::{Form, FormState, NumberRange};
    use egui_mineral_material::text_inputs::FormExt;

    #[derive(Default, Form)]
    struct Prefs {
        #[form(label = "Notify", kind = Switch, required)]
        notify: bool,
        #[form(label = "Level", kind = Slider, range = 0.0..=10.0, check = NumberRange::at_least(5.0))]
        level: f32,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Prefs::default()),
        |ui, (state, value)| {
            Form::new("p", value).state(state).show_all(ui);
        },
    );
    h.click("p-submit-button");
    h.run();
    let (mut state, mut value) = std::mem::take(&mut h.state_mut().value);
    assert!(state.field(Prefs::KEYS.notify).and_then(|f| f.error()).is_some());
    assert!(state.field(Prefs::KEYS.level).and_then(|f| f.error()).is_some());
    let p = crate::support::render_on(SCREEN, |ui| {
        Form::new("p", &mut value).state(&mut state).show_all(ui);
    });
    let below = p.text("This field is required");
    assert!(
        below.top() >= p.rect("p-notify-switch").bottom(),
        "the error goes under the switch"
    );
    assert!(p.text("Enter a number of at least 5").top() >= p.rect("p-level-slider").bottom());
}

#[cfg(feature = "extras")]
#[test]
fn form_number_field_binds_integers_and_validates_them() {
    use egui_mineral_material::{
        egui_mineral::form::{Form, FormState, NumberRange},
        text_inputs::FormExt,
    };

    #[derive(Default, Form)]
    struct Exp {
        #[form(range = 0.0..=10.0, check = NumberRange::at_most(1.0))]
        years: u8,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Exp::default(), false),
        |ui, (state, value, submitted)| {
            *submitted |= Form::new("f", value).state(state).show_all(ui).submitted;
        },
    );
    h.click("f-years-increment");
    h.click("f-years-increment");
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
    use egui_mineral::form::{DynEdit, DynForm, DynValue, DynValues, Form, FormState};
    use egui_mineral_material::text_inputs::FormExt;

    let mut h = harness(
        SCREEN,
        (FormState::default(), DynValues::default(), false, Vec::<DynEdit>::new()),
        |ui, (state, values, submitted, edits)| {
            let schema = plugin_form();
            let mut form = DynForm::new(&schema, values);
            let r = Form::new("p", &mut form).state(state).show_all(ui);
            *submitted |= r.submitted;
            edits.extend(r.edits);
        },
    );
    h.run();
    for key in [
        "p-name-field",
        "p-terms-checkbox",
        "p-notify-switch",
        "p-role-select",
        "p-roles-select",
        "p-level-slider",
        "p-count-field",
    ] {
        assert!(h.rect(key).width() > 0.0, "{key} shown");
    }
    h.click("p-submit-button");
    assert!(!h.state().value.2, "the blank required name blocks");
    h.click("p-role-select");
    h.run();
    h.click("p-role-select-0-option");
    set_name(&mut h.state_mut().value.1, "Ann");
    h.run();
    h.click("p-submit-button");
    let (_, value, submitted, edits) = &h.state().value;
    assert!(*submitted);
    let dev = DynValue::Pick(Some("dev".into()));
    assert_eq!(value.get("role"), Some(&dev));
    assert!(edits.iter().any(|e| e.key == "role" && e.value == dev), "{edits:?}");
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
fn form_applies_edits_live_with_mixed_disabled_and_sections() {
    use egui_mineral::{form::Form, select::Check};
    use egui_mineral_material::text_inputs::FormExt;

    let mut h = harness(SCREEN, Live::default(), |ui, (state, value, mixed, edits)| {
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
    h.state_mut().value.2 = vec![Inspector::KEYS.name.into(), Inspector::KEYS.visible.into()];
    h.run();
    assert!(h.tree().find_key("f-submit-button").is_none(), "no submit control");
    assert_eq!(h.node("f-visible-checkbox").state.checked, Some(Check::Mixed));
    assert!(h.node("f-glow-switch").state.disabled, "enabled_if is false");
    assert!(
        h.tree().nodes.iter().any(|n| n.name == "Advanced"),
        "the section heads the note"
    );

    h.state_mut().value.2.clear();
    h.click("f-name-field");
    h.type_text("ab");
    assert_eq!(h.state().value.1.name, "", "the draft waits for Enter");
    assert_eq!(h.state().value.3, []);
    h.press(Key::Enter);
    let (_, value, _, edits) = &h.state().value;
    assert_eq!(value.name, "ab");
    assert_eq!(edits, &[InspectorEdit::Name("ab".into())], "one edit per commit");
}

#[test]
fn form_reports_typed_text_pending_until_committed() {
    use egui_mineral::form::{Form, FormState, Pending};
    use egui_mineral_material::text_inputs::FormExt;

    type App = (
        FormState,
        Inspector,
        Option<Pending<InspectorEdit>>,
        Vec<InspectorEdit>,
        bool,
    );
    let mut h = harness(SCREEN, App::default(), |ui, (state, value, pending, edits, commit)| {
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
    h.type_text("ab");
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
fn form_mixed_text_shows_blank() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_material::text_inputs::FormExt;

    let (mut state, mut value) = (
        FormState::default(),
        Inspector {
            name: "kept".into(),
            ..Inspector::default()
        },
    );
    let mixed = [Inspector::KEYS.name.into()];
    let p = crate::support::render_on(SCREEN, |ui| {
        Form::new("f", &mut value).state(&mut state).mixed(&mixed).show_all(ui);
    });
    assert_eq!(p.node("f-name-field").value.as_deref(), Some(""));
    assert_eq!(value.name, "kept", "showing a mixed field leaves its value");
}

#[cfg(feature = "extras")]
#[test]
fn form_number_options_reach_the_number_field() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_material::text_inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Probe {
        #[form(kind = Number, range = 0.0..=10.0, step = 0.5, suffix = "mm")]
        size: Option<f64>,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Probe::default()),
        |ui, (state, value)| {
            Form::new("f", value).state(state).show_all(ui);
        },
    );
    h.click("f-size-increment");
    assert_eq!(h.state().value.1.size, Some(0.0), "a step from blank lands nearest 0");
    h.click("f-size-increment");
    assert_eq!(h.state().value.1.size, Some(0.5), "steps follow the step option");
    let (mut state, mut value) = std::mem::take(&mut h.state_mut().value);
    let p = crate::support::render_on(SCREEN, |ui| {
        Form::new("f", &mut value).state(&mut state).show_all(ui);
    });
    assert!(p.text("mm").width() > 0.0, "the suffix is painted");
}

#[cfg(feature = "extras")]
#[test]
fn form_number_increment_and_scrub_reach_the_number_field() {
    use egui_mineral::{
        form::{Form, FormState},
        range::ScrubRate,
    };
    use egui_mineral_material::text_inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Probe {
        #[form(range = 0.0..=100.0, step = 1.0, increment = 5.0, scrub = ScrubRate::Pixels(10.0))]
        count: f64,
    }

    let mut h = harness(
        SCREEN,
        (FormState::default(), Probe::default()),
        |ui, (state, value)| {
            Form::new("f", value).state(state).show_all(ui);
        },
    );
    let from = h.rect("f-count-field").center();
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
    let mut h = harness(SCREEN, S::default(), |ui, (state, value, focus, inner, outer)| {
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
    h.type_text("hi");
    assert_eq!(h.state().value.1.note, "hi", "the id focuses the input");
}

#[test]
fn form_context_drives_show_if_and_enabled_if() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_material::text_inputs::FormExt;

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
        SCREEN,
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
    use egui_mineral_material::text_inputs::FormExt;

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
        SCREEN,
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
    use egui_mineral_material::text_inputs::FormExt;

    #[derive(Default, egui_mineral::form::Form)]
    struct Coating {
        name: String,
        note: String,
        #[form(kind = Switch)]
        glow: bool,
    }

    // (state, value, group enabled)
    let mut h = harness(
        SCREEN,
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
    use egui_mineral_material::text_inputs::FormExt;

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
        SCREEN,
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
    use egui_mineral_material::text_inputs::FormExt;

    let stop = |id, name: &str| Stop { id, name: name.into() };
    let start = Stops {
        stops: vec![stop(1, "aaa"), stop(2, "bb"), stop(3, "c")],
    };
    let mut h = harness(SCREEN, (FormState::default(), start), |ui, (state, value)| {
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
    h.type_text("xyz");
    h.run();
    let names = |h: &Harness<'_, (FormState, Stops)>| -> Vec<(u32, String)> {
        h.state().value.1.stops.iter().map(|s| (s.id, s.name.clone())).collect()
    };
    assert_eq!(names(&h)[0], (3, "cxyz".into()), "the edited item moved first");
    h.type_text("w");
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
    use egui_mineral_material::text_inputs::FormExt;

    type App = (FormState, Tool, Vec<ToolEdit>);
    let mut h = harness(SCREEN, App::default(), |ui, (state, value, edits)| {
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
    #[form(label = "Role", choices = ROLES)]
    role: Role,
}

#[test]
fn a_required_pick_holds_its_value_and_empty_optional_text_is_none() {
    use egui_mineral::form::{Form, FormState};
    use egui_mineral_material::text_inputs::FormExt;

    let value = Profile {
        nick: Some("x".into()),
        role: Role::Pm,
    };
    let mut h = harness(SCREEN, (FormState::default(), value), |ui, (state, value)| {
        Form::new("p", value).state(state).submit_control(false).show_all(ui);
    });
    h.press(Key::Tab);
    h.press(Key::Backspace);
    h.run();
    assert_eq!(h.state().value.1.nick, None, "cleared text is None");
    h.type_text("ann");
    h.run();
    assert_eq!(h.state().value.1.nick.as_deref(), Some("ann"));
    h.click("p-role-select");
    h.run();
    h.click("p-role-select-0-option");
    h.run();
    assert_eq!(h.state().value.1.role, Role::Dev);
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
        SCREEN,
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
    let pointer = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.hover_at(handle);
    h.run();
    h.input_mut().events.push(pointer(handle, true));
    h.run();
    for y in [handle.y + 10.0, below] {
        h.input_mut()
            .events
            .push(egui::Event::PointerMoved(egui::pos2(handle.x, y)));
        h.run();
    }
    h.input_mut().events.push(pointer(egui::pos2(handle.x, below), false));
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
    assert!(
        h.state()
            .value
            .2
            .iter()
            .any(|e| matches!(e, RecipeEdit::Steps(ListEdit::Inserted { index: 3, .. })))
    );
    h.state_mut().value.3 = true;
    h.run();
    assert_eq!(h.state().value.1.steps, []);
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
    use egui_mineral_material::text_inputs::FormExt;
    let mut h = harness(
        SCREEN,
        (Layout::default(), Vec::new()),
        |ui, (l, edits): &mut (Layout, Vec<LayoutEdit>)| {
            edits.extend(egui_mineral::form::Form::new("f", l).show_all(ui).edits);
        },
    );
    h.run();
    h.click("f-align-select");
    h.run();
    h.click("f-align-select-align-end-option");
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
    use egui_mineral_material::text_inputs::FormExt;

    let mut h = harness(
        SCREEN,
        (Spacing::default(), None),
        |ui, (value, pending): &mut (Spacing, Option<Pending<SpacingEdit>>)| {
            *pending = Form::new("f", value).show_all(ui).pending;
        },
    );
    h.run();
    h.click("f-gap-field");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.type_text("12");
    let edit = h.state().value.1.clone().and_then(|p| p.edit);
    assert_eq!(edit, Some(SpacingEdit::Gap(12.0)));
    assert_eq!(h.state().value.0.gap, 0.0, "not applied");

    h.press(Key::Enter);
    h.click("f-margin-field");
    h.type_text("7");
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
    use egui_mineral_material::text_inputs::FormExt;

    let mut h = harness(
        SCREEN,
        (Paragraph::default(), Vec::new()),
        |ui, (p, edits): &mut (Paragraph, Vec<ParagraphEdit>)| {
            edits.extend(egui_mineral::form::Form::new("f", p).show_all(ui).edits);
        },
    );
    h.run();
    assert_eq!(h.node("f-spacing-field").value.as_deref(), Some("1.5"));
    h.click("f-spacing-increment");
    h.run();
    assert_eq!(h.state().value.0.spacing, LineSpacing::Double);
    assert_eq!(h.state().value.1, [ParagraphEdit::Spacing(LineSpacing::Double)]);
    h.click("f-spacing-increment");
    h.run();
    assert_eq!(h.state().value.0.spacing, LineSpacing::Double, "the last choice holds");

    h.click("f-spacing-field");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.type_text("single");
    h.press(Key::Enter);
    assert_eq!(
        h.state().value.0.spacing,
        LineSpacing::Single,
        "a typed label picks its choice"
    );
}
