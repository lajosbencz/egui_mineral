use egui_kittest::kittest::Queryable as _;
use egui_mineral_material::{
    egui_mineral::form::{Form, FormState, FormUi},
    prelude::*,
};

use crate::support::{Harness, MineralHarness, SCREEN, harness};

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

egui_mineral_material::view! {
    fn member_row(bind m: Member) {
        Row { m.name { cell.stretch } }
    }

    fn team_form(bind t: Team) -> Act {
        Row { t.title { cell.stretch, prefix: "#", } t.public }
        for m in t.members [remove, reorder, append: "Add member"] {
            member_row(m)
        }
        Row {
            FormError { cell.stretch }
            PushButton("Cancel") { key: "cancel", clicked => Act::Cancel, }
            Submit
        }
    }
}

type State = (FormState, Team, Option<Act>, bool);

fn team() -> Harness<'static, State> {
    harness(
        SCREEN,
        (FormState::default(), Team::default(), None, false),
        |ui, (state, value, act, submitted)| {
            let r = Form::new("team", value).state(state).show_with(ui, team_form);
            *act = act.or(r.inner.first().copied());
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
    h.click(&format!("team-members-{n}-name-field"));
    h.type_text(name);
    h.run();
}

#[test]
fn view_list_controls_add_reorder_and_remove_items() {
    let mut h = team();
    add(&mut h, "Ann");
    add(&mut h, "Bob");
    assert_eq!(names(&h), ["Ann", "Bob"]);
    assert!(
        h.node("team-members-0-move-up-button").state.disabled,
        "the first item's move up greys out and keeps its place"
    );
    assert!(h.node("team-members-1-move-down-button").state.disabled);
    assert!(!h.node("team-members-1-move-up-button").state.disabled);
    let (up, down) = (
        h.rect("team-members-0-move-up-button"),
        h.rect("team-members-1-move-up-button"),
    );
    assert!((up.left() - down.left()).abs() < 0.5, "rows keep their cells");
    h.click("team-members-0-move-up-button");
    h.run();
    assert_eq!(names(&h), ["Ann", "Bob"], "a greyed out move does nothing");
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
    h.click("team-members-0-name-field");
    h.type_text("Ann");
    h.click("team-submit-button");
    assert!(h.state().value.3);
    h.click("team-cancel-button");
    assert_eq!(h.state().value.2, Some(Act::Cancel));
}

#[test]
fn view_row_stretches_the_flagged_field() {
    let h = team();
    let (title, public) = (h.rect("team-title-field"), h.rect("team-public-checkbox"));
    assert!(title.width() > public.width() * 2.0, "{title:?} {public:?}");
    assert!(title.max.x <= public.min.x, "{title:?} {public:?}");
}

#[derive(Default, Form)]
struct Profile {
    #[form(label = "Advanced")]
    advanced: bool,
    #[form(nested)]
    lead: Member,
    #[form(list)]
    tags: Vec<Member>,
}

egui_mineral_material::view! {
    fn profile_form(bind p: Profile, note: &str) {
        Column {
            gap: 4.0,
            p.advanced,
            if p.advanced {
                member_row(p.lead)
            } else {
                { f.content(|ui, value| ui.label(format!("{note} {}", value.tags.len()))); }
            }
            Divider,
            for t in p.tags [divider, append: "Add tag", make: || Member { name: "new".into() }] {
                t.name
            }
            Row { Spacer, Submit }
        }
    }
}

#[test]
fn view_branches_nest_and_add_with_a_value() {
    let mut h = harness(
        SCREEN,
        (FormState::default(), Profile::default()),
        |ui, (state, value)| {
            Form::new("p", value)
                .state(state)
                .show_with(ui, |f| profile_form(f, "tags"));
        },
    );
    assert!(
        h.tree().find_key("p-lead-name-field").is_none(),
        "the else branch shows"
    );
    assert!(h.query_by_label("tags 0").is_some());
    h.click("p-tags-add-button");
    h.run();
    assert_eq!(h.state().value.1.tags, [Member { name: "new".into() }]);
    h.click("p-advanced-checkbox");
    h.run();
    assert!(
        h.tree().find_key("p-lead-name-field").is_some(),
        "the nested component shows"
    );
    let (submit, screen) = (h.rect("p-submit-button"), SCREEN.x);
    assert!(
        submit.max.x > screen * 0.8,
        "the spacer pushes submit to the end: {submit:?}"
    );
}

// Hand-written layout, placed from `view!` like a generated one.
fn title_only(f: &mut FormUi<'_, '_, Material, Team>) {
    f.show(Team::KEYS.title);
}

egui_mineral_material::view! {
    fn team_dialog(bind t: Team, open: &mut bool) {
        FormDialog("Team", open) {
            key: "dialog",
            title_only(t),
            Row { Spacer, Submit }
        }
    }
}

#[test]
fn view_form_dialog_submits_inside_and_closes_on_dismissal() {
    let mut h = harness(
        SCREEN,
        (FormState::default(), Team::default(), true, false),
        |ui, (state, value, open, submitted)| {
            let r = Form::new("team", value)
                .state(state)
                .show_with(ui, |f| team_dialog(f, open));
            if r.submitted {
                *open = false;
                *submitted = true;
            }
        },
    );
    h.run();
    h.click("team-title-field");
    h.type_text("Core");
    h.click("team-submit-button");
    h.run();
    let (_, value, open, submitted) = &h.state().value;
    assert!(*submitted && !*open, "the app closes on submitted");
    assert_eq!(value.title, "Core");
    assert!(
        h.tree().find_key("team-title-field").is_none(),
        "closed dialogs show no content"
    );
    h.state_mut().value.2 = true;
    h.run();
    h.press(egui::Key::Escape);
    h.run();
    assert!(!h.state().value.2, "a dismissal clears open");
}

#[derive(Default, Form)]
struct Card {
    #[form(label = "Number", required)]
    number: String,
}

#[derive(Default, Form)]
struct Bank {
    #[form(label = "Iban")]
    iban: String,
}

#[derive(Form)]
enum Payment {
    Card(Card),
    Bank(Bank),
    Cash,
}

#[derive(Form)]
struct Checkout {
    #[form(label = "Note")]
    note: String,
    #[form(nested)]
    payment: Payment,
}

egui_mineral_material::view! {
    fn checkout_form(bind c: Checkout, query: String) {
        Filtered(|label: &str| label.contains(query.as_str())) { c.note },
        match c.payment {
            Payment::Card(card) => { card.number },
            Payment::Bank(b) => { b.iban },
            _ => { Section("Pay at the counter") },
        }
    }
}

#[test]
fn view_matches_enum_variants_and_filters_fields() {
    let mut h = harness(
        SCREEN,
        (
            FormState::default(),
            Checkout {
                note: String::new(),
                payment: Payment::Card(Card::default()),
            },
            String::new(),
        ),
        |ui, (state, value, query)| {
            Form::new("chk", value)
                .state(state)
                .show_with(ui, |f| checkout_form(f, query.clone()));
        },
    );
    h.run();
    let shown = |h: &Harness<'_, _>, key: &str| h.tree().find_key(key).is_some();
    assert!(shown(&h, "chk-note-field"), "an empty filter keeps every field");
    assert!(
        shown(&h, "chk-payment-card-number-field"),
        "the card arm binds the card"
    );
    assert!(!shown(&h, "chk-payment-bank-iban-field"));
    h.state_mut().value.1.payment = Payment::Bank(Bank::default());
    h.state_mut().value.2 = "zzz".into();
    h.run();
    assert!(shown(&h, "chk-payment-bank-iban-field"), "the bank arm binds the bank");
    assert!(!shown(&h, "chk-payment-card-number-field"));
    assert!(!shown(&h, "chk-note-field"), "the filter hides the note");
    h.state_mut().value.1.payment = Payment::Cash;
    h.run();
    assert!(
        h.tree().nodes.iter().any(|n| n.name == "Pay at the counter"),
        "a unit arm places its own content"
    );
}

egui_mineral_material::view! {
    fn locked_note(bind c: Checkout, locked: bool) {
        Enabled(!locked) { c.note },
    }
}

#[test]
fn view_enabled_greys_out_its_children() {
    let mut h = harness(
        SCREEN,
        (
            FormState::default(),
            Checkout {
                note: String::new(),
                payment: Payment::Cash,
            },
            true,
        ),
        |ui, (state, value, locked)| {
            Form::new("chk", value)
                .state(state)
                .show_with(ui, |f| locked_note(f, *locked));
        },
    );
    h.run();
    assert!(h.node("chk-note-field").state.disabled);
    h.state_mut().value.2 = false;
    h.run();
    assert!(!h.node("chk-note-field").state.disabled);
}

egui_mineral_material::view! {
    fn crew_table(bind t: Team, rects: &mut Vec<egui::Rect>) {
        Table {
            for m in t.members [
                cells,
                reorder,
                remove,
                .label(egui_mineral::form::ListAction::Remove, "Drop"),
                .tooltip(egui_mineral::form::ListAction::Remove, "Drop the member"),
            ] => *rects {
                m.name
            }
        }
    }
}

#[test]
fn view_list_controls_as_table_cells_report_row_rects() {
    let mut h = harness(
        SCREEN,
        (FormState::default(), Team::default(), Vec::new()),
        |ui, (state, value, rects)| {
            let _: egui_mineral::form::FormResponse<Team> = Form::new("team", value)
                .state(state)
                .submit_control(false)
                .show_with(ui, |f| crew_table(f, rects));
        },
    );
    h.state_mut().value.1.members = vec![Member { name: "Ann".into() }, Member { name: "Bob".into() }];
    h.run();
    h.run();
    let (name, up, down, drop) = (
        h.rect("team-members-0-name-field"),
        h.rect("team-members-0-move-up-button"),
        h.rect("team-members-0-move-down-button"),
        h.rect("team-members-0-remove-button"),
    );
    assert!(
        name.right() <= up.left() && up.right() <= down.left() && down.right() <= drop.left(),
        "one cell each: {name:?} {up:?} {down:?} {drop:?}"
    );
    let second = h.rect("team-members-1-remove-button");
    assert!((drop.left() - second.left()).abs() < 0.5, "controls keep their columns");
    assert!(second.top() > drop.bottom(), "one table row per item");
    assert_eq!(
        h.node("team-members-0-remove-button").name,
        "Drop",
        "a two-argument builder"
    );
    assert!(
        h.query_all_by_label("Name")
            .any(|n| n.rect().bottom() <= name.top() && (n.rect().left() - name.left()).abs() < 1.0),
        "the field label heads its column"
    );
    let rects = h.state().value.2.clone();
    assert_eq!(rects.len(), 2, "`=> *rects` assigns the row rects");
    assert!(
        rects[0].intersects(name) && rects[0].contains_rect(drop) && rects[1].top() >= rects[0].bottom(),
        "the field and its controls: {rects:?} {name:?}"
    );
}

struct Shift {
    night: bool,
}

#[derive(Default, Form)]
#[form(context = Shift)]
struct Crew {
    #[form(nested)]
    lead: Member,
    #[form(list)]
    members: Vec<Member>,
    #[form(label = "Public")]
    public: bool,
}

egui_mineral_material::view! {
    fn headed<T>(bind x: T, heading: String = "Lead".to_owned()) where T: egui_mineral::form::FormFields<Material> {
        Section(heading)
        ..x
    }

    fn crew_form(bind c: Crew, context s: Shift) {
        headed(c[Crew::KEYS.lead]) { heading: "Boss".to_owned() }
        if s.night { Note("Night shift") }
        for (m, item) in c.members [drag, remove] {
            Row { m.name { cell.stretch } Controls(item) }
        }
        ListAdd(c.members, "Add member") { make: || Member { name: "New".into() } }
        InlineLabel
        c.public
        PushButton("Clear") { key: "clear", clicked => set c.members = Vec::new(), }
    }
}

#[test]
fn view_nodes_map_to_form_ui_fns() {
    use egui_mineral::form::ListEdit;

    type App = (Crew, Shift, Vec<CrewEdit>);
    let mut h = harness(
        SCREEN,
        (Crew::default(), Shift { night: true }, Vec::new()),
        |ui, (value, shift, edits): &mut App| {
            let r = Form::with_context("crew", value, shift)
                .submit_control(false)
                .show_with(ui, crew_form);
            edits.extend(r.edits);
        },
    );
    h.run();
    assert!(h.query_by_label("Boss").is_some(), "the prop reaches the generic fn");
    assert!(
        h.rect("crew-lead-name-field").width() > 0.0,
        "nested by its key expression"
    );
    assert!(h.query_by_label("Night shift").is_some(), "the typed context");
    h.click("crew-members-add-button");
    h.click("crew-members-add-button");
    assert_eq!(h.state().value.0.members.len(), 2);
    assert_eq!(h.state().value.0.members[0].name, "New");
    assert!(
        h.rect("crew-members-1-drag-button").width() > 0.0,
        "the item places its controls"
    );
    h.click("crew-members-1-remove-button");
    assert_eq!(h.state().value.0.members.len(), 1);
    h.click("crew-members-add-button");
    h.click("crew-clear-button");
    assert_eq!(h.state().value.0.members, []);
    let edits = &h.state().value.2;
    assert!(
        edits.contains(&CrewEdit::Members(ListEdit::Removed { index: 1 })),
        "{edits:?}"
    );
    assert!(
        edits
            .iter()
            .any(|e| matches!(e, CrewEdit::Members(ListEdit::Replaced(_)))),
        "{edits:?}"
    );
}
