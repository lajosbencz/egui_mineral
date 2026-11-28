use egui::Event;
use egui_mineral_fluent::{
    egui_mineral::form::{Form, FormState},
    prelude::*,
};

use crate::support::{FluentHarness, Harness, harness};

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Member {
    #[form(label = "Name", required)]
    name: String,
}

#[derive(Default, Form)]
struct Team {
    #[form(label = "Team")]
    title: String,
    #[form(label = "Public")]
    public: bool,
    #[form(list)]
    members: Vec<Member>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Cancel,
}

egui_mineral_fluent::view! {
    component MemberRow(m: Member) {
        Row { m.name { stretch } }
    }

    component TeamForm(t: Team) -> Act {
        Row { t.title { stretch, icon_before: egui_mineral_fluent::icons::ICON_PEOPLE }, t.public },
        for m in t.members [remove, reorder, add: "Add member"] {
            MemberRow(m)
        }
        Row {
            FormError { stretch },
            PushButton("Cancel") { key: "cancel", on: Act::Cancel },
            Submit,
        }
    }
}

type State = (FormState, Team, Option<Act>, bool);

fn team() -> Harness<'static, State> {
    harness(
        (FormState::default(), Team::default(), None, false),
        |ui, (state, value, act, submitted)| {
            let r = TeamForm::show(ui, Form::new("team", state, value));
            *act = act.or(r.inner);
            *submitted |= r.submitted;
        },
    )
}

fn names<'h>(h: &'h Harness<'_, State>) -> Vec<&'h str> {
    h.state().value.1.members.iter().map(|m| m.name.as_str()).collect()
}

fn add(h: &mut Harness<'_, State>, name: &str) {
    h.click("team-members-add-button");
    h.run();
    let n = h.state().value.1.members.len().saturating_sub(1);
    h.click(&format!("team-members-{n}-name-input"));
    h.event(Event::Text(name.into()));
    h.run();
}

#[test]
fn view_list_controls_add_reorder_and_remove_items() {
    let mut h = team();
    add(&mut h, "Ann");
    add(&mut h, "Bob");
    assert_eq!(names(&h), ["Ann", "Bob"]);
    assert!(
        h.tree().find_key("team-members-0-move-up-button").is_none(),
        "the first item has no move up"
    );
    h.click("team-members-0-move-down-button");
    h.run();
    assert_eq!(names(&h), ["Bob", "Ann"]);
    h.click("team-members-0-remove-button");
    h.run();
    assert_eq!(names(&h), ["Ann"]);
}

#[test]
fn view_submits_through_the_placed_submit_and_reports_actions() {
    let mut h = team();
    h.click("team-members-add-button");
    h.run();
    h.click("team-submit-button");
    assert!(!h.state().value.3, "the required item name blocks");
    h.click("team-members-0-name-input");
    h.event(Event::Text("Ann".into()));
    h.click("team-submit-button");
    assert!(h.state().value.3);
    h.click("team-cancel-button");
    assert_eq!(h.state().value.2, Some(Act::Cancel));
}

#[test]
fn view_row_stretches_the_flagged_field() {
    let h = team();
    let (title, public) = (h.rect("team-title-input"), h.rect("team-public-checkbox"));
    assert!(title.width() > public.width() * 2.0, "{title:?} {public:?}");
    assert!(title.max.x <= public.min.x, "{title:?} {public:?}");
}
