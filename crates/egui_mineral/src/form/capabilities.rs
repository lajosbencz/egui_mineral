// One test per covered row of docs/forms-capabilities.md, named after it.

use std::cell::RefCell;

use super::*;
use crate::test_support::{TestKit, harness};

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Probe {
    qty: u32,
    unit: u32,
}

thread_local! {
    // Label slot and rect of each field a widget showed.
    static SEEN: RefCell<Vec<(LabelSlot, egui::Rect)>> = const { RefCell::new(Vec::new()) };
}

fn seen(ui: &mut MineralUi<'_, TestKit>, f: &mut FieldCtx<'_, u32>) -> egui::Response {
    let r = ui.allocate_response(egui::vec2(20.0, 10.0), egui::Sense::click());
    SEEN.with_borrow_mut(|s| s.push((f.label_slot(), r.rect)));
    r
}

// Shows `Probe` twice through `add` and returns what the widgets saw on the second pass.
fn shown(mut add: impl FnMut(&mut FormUi<'_, '_, TestKit, Probe>)) -> Vec<(LabelSlot, egui::Rect)> {
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Probe)| {
            SEEN.with_borrow_mut(Vec::clear);
            Form::new("p", value).state(state).show_with(ui, &mut add);
        },
        (FormState::default(), Probe::default()),
    );
    h.run();
    h.run();
    SEEN.with_borrow(Clone::clone)
}

#[test]
fn accessible_name_without_a_drawn_label() {
    let plain = shown(|f| {
        f.custom(Probe::KEYS.qty, seen);
    });
    let hidden = shown(|f| {
        f.hidden_label().custom(Probe::KEYS.qty, seen);
        f.custom(Probe::KEYS.unit, seen);
    });
    assert_eq!(plain[0].0, LabelSlot::Own);
    assert_eq!(hidden[0].0, LabelSlot::External, "hidden, still the accessible name");
    assert_eq!(hidden[1].0, LabelSlot::Own, "only the next field");

    let in_grid = |hide: bool| {
        shown(move |f| {
            f.within(LabelGrid::new("g"), |f| {
                if hide {
                    f.hidden_label();
                }
                f.custom(Probe::KEYS.qty, seen);
            });
        })
    };
    let (labelled, bare) = (in_grid(false), in_grid(true));
    assert_eq!(bare[0].0, LabelSlot::External);
    assert!(
        bare[0].1.left() < labelled[0].1.left(),
        "no label column for it: {bare:?} {labelled:?}"
    );
}

#[test]
fn a_label_grid_row_spanning_both_columns() {
    let p = shown(|f| {
        f.within(
            LabelGrid::new("g").stack_below(crate::layout::StackBelow::Width(0.0)),
            |f| {
                f.custom(Probe::KEYS.qty, seen);
                f.cell(Cell::new().span(2)).custom(Probe::KEYS.unit, seen);
            },
        );
    });
    assert_eq!(p[0].0, LabelSlot::External);
    assert_eq!(p[1].0, LabelSlot::Own, "the spanning field draws its label: {p:?}");
    // Panel margin 8.
    assert!((p[1].1.left() - 8.0).abs() < 0.5, "it starts the row: {p:?}");
    assert!(
        p[0].1.left() > p[1].1.left() + 1.0,
        "the other sits in the control column: {p:?}"
    );
}

#[test]
fn a_disabled_field_greys_its_label() {
    let labels = |stack: f32| {
        super::tests::TEXTS.with_borrow_mut(Vec::clear);
        shown(|f| {
            f.within(
                LabelGrid::new("g").stack_below(crate::layout::StackBelow::Width(stack)),
                |f| {
                    f.enabled(false, |f| f.custom(Probe::KEYS.qty, seen));
                    f.custom(Probe::KEYS.unit, seen);
                    f.enabled(false, |f| {
                        f.labelled("Both", |f| {
                            f.custom(Probe::KEYS.unit, seen);
                        })
                    });
                },
            );
        });
        // The second pass's labels.
        let texts = super::tests::TEXTS.with_borrow(Clone::clone);
        texts[texts.len() - 3..].to_vec()
    };
    for (layout, stack) in [("side by side", 0.0), ("stacked", f32::INFINITY)] {
        assert_eq!(
            labels(stack),
            [("Qty".into(), false), ("Unit".into(), true), ("Both".into(), false)],
            "{layout}"
        );
    }
}

#[test]
fn a_row_with_its_own_least_height() {
    fn pitches<C: Container<TestKit>>(container: impl Fn() -> C) -> (f32, f32) {
        let p = shown(|f| {
            f.within(container(), |f| {
                f.custom(Probe::KEYS.qty, seen);
                f.end_row();
                f.cell(Cell::new().min_height(0.0)).custom(Probe::KEYS.unit, seen);
                f.end_row();
                f.custom(Probe::KEYS.qty, seen);
            });
        });
        (p[1].1.top() - p[0].1.top(), p[2].1.top() - p[1].1.top())
    }
    for (name, (grid, own)) in [
        ("label grid", pitches(|| LabelGrid::new("g").min_row_height(40.0))),
        ("column", pitches(|| Column::new().min_row_height(40.0))),
        ("table", pitches(|| Table::new("t").min_row_height(40.0))),
    ] {
        assert!(grid >= 40.0, "{name}: the container's least height: {grid}");
        assert!(own < 40.0, "{name}: the row's own: {own}");
    }
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Gain {
    #[form(range = 0.0..=2.0, decimals = 1)]
    level: f64,
    #[form(range = 0.5..=2.0)]
    floor: f32,
    #[form(decimals = 1)]
    free: f64,
}

#[test]
fn conform_keeps_stored_digits_and_replaces_nan_in_a_range() {
    let mut value = Gain {
        level: 1.234_567,
        floor: f32::NAN,
        free: f64::NAN,
    };
    let edits = value.conform(&());
    assert_eq!(value.level, 1.234_567, "digits beyond those shown stay");
    assert_eq!(value.floor, 0.5, "the in-range value nearest 0");
    assert!(value.free.is_nan(), "no range to conform to");
    assert_eq!(edits, [GainEdit::Floor(0.5)]);
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Line {
    id: u32,
    qty: u32,
}

impl Line {
    fn id(&self) -> u32 {
        self.id
    }
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Sheet {
    qty: u32,
    #[form(nested)]
    main: Line,
    #[form(nested)]
    extra: Option<Line>,
    #[form(list)]
    rows: Vec<Line>,
    #[form(list, key = Line::id)]
    keyed: Vec<Line>,
}

#[test]
fn field_an_edit_sets() {
    fn bump(ui: &mut MineralUi<'_, TestKit>, c: &mut FieldCtx<'_, u32>) -> egui::Response {
        c.edit(|v| {
            *v += 1;
            let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
            (r, Interaction::commit())
        })
    }
    type App = (FormState, Sheet, Vec<(SheetEdit, FormEdit)>);
    let line = |id| Line { id, qty: 1 };
    let mut h = harness(
        |ui, (state, value, seen): &mut App| {
            let r = Form::new("s", value).state(state).show_with(ui, |f| {
                f.custom(Sheet::KEYS.qty, bump);
                f.nested(Sheet::KEYS.main, |f| f.custom(Line::KEYS.qty, bump));
                f.optional(Sheet::KEYS.extra, |f| f.custom(Line::KEYS.qty, bump));
                f.list(Sheet::KEYS.rows, |f, _| {
                    f.custom(Line::KEYS.qty, bump);
                });
                f.list(Sheet::KEYS.keyed, |f, _| {
                    f.custom(Line::KEYS.qty, bump);
                });
            });
            *seen = r.edits.into_iter().zip(r.paths).collect();
        },
        (
            FormState::default(),
            Sheet {
                extra: Some(line(1)),
                rows: vec![line(1), line(2)],
                keyed: vec![line(7), line(9)],
                ..Sheet::default()
            },
            Vec::new(),
        ),
    );
    h.run();
    let (value, seen) = (&h.state().value.1, &h.state().value.2);
    assert_eq!(seen.len(), 7, "{seen:?}");
    for (edit, reported) in seen {
        assert_eq!(&value.edit_path(edit), reported.path(), "{edit:?}");
    }
    let structural = SheetEdit::Rows(ListEdit::Removed { index: 0 });
    assert_eq!(value.edit_path(&structural), Sheet::KEYS.rows.into());
    assert_eq!(
        value.edit_path(&SheetEdit::Keyed(ListEdit::Item {
            index: 1,
            edit: LineEdit::Qty(3),
        })),
        Sheet::KEYS.keyed.item(1, &value.keyed[1]).then(Line::KEYS.qty),
        "keyed by the item, not its index"
    );
}

#[derive(Default, Form)]
enum Mode {
    #[default]
    Off,
    On(Line),
}

#[test]
fn field_an_edit_sets_inside_an_enum_variant() {
    let edit = ModeEdit::On(LineEdit::Qty(2));
    assert_eq!(
        Mode::On(Line::default()).edit_path(&edit),
        FieldPath::from(Mode::KEYS.on).then(Line::KEYS.qty)
    );
    assert_eq!(
        Mode::Off.edit_path(&edit),
        Mode::KEYS.on.into(),
        "an inactive variant's own path"
    );
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Stop {
    #[form(range = 0.0..=1.0)]
    at: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Gradient {
    #[form(range = 0.0..=10.0, step = 0.5)]
    width: f64,
    #[form(range = 1.0..=8.0)]
    count: Option<u8>,
    #[form(list)]
    stops: Vec<Stop>,
}

#[test]
fn rules_declared_once_run_without_a_ui() {
    let mut value = Gradient {
        width: 12.3,
        count: Some(0),
        stops: vec![Stop { at: 0.5 }, Stop { at: -2.0 }],
    };
    let edits = value.conform(&());
    assert_eq!(
        value,
        Gradient {
            width: 10.0,
            count: Some(1),
            stops: vec![Stop { at: 0.5 }, Stop { at: 0.0 }],
        }
    );
    let paths: Vec<_> = edits.iter().map(|e| value.edit_path(e)).collect();
    assert_eq!(
        paths,
        [
            Gradient::KEYS.width.into(),
            Gradient::KEYS.count.into(),
            Gradient::KEYS.stops.at(1).then(Stop::KEYS.at),
        ]
    );
    assert!(value.conform(&()).is_empty(), "conformed values stay");

    let snapped = Gradient {
        width: 3.3,
        ..value.clone()
    };
    assert_eq!(
        Gradient::KEYS
            .width
            .spec(&snapped, &())
            .options()
            .range_for::<f64>()
            .snap(3.3),
        3.5,
        "specs read without a form"
    );
}

#[test]
fn enter_presses_the_default_action_after_committing_the_draft() {
    // (enter submits, Enter pressed this pass, submitted with the value)
    type App = (FormState, Probe, bool, bool, Option<u32>);
    let run = |on_enter: bool| {
        let mut h = harness(
            |ui, (state, value, on_enter, enter, submitted): &mut App| {
                let enter = std::mem::take(enter);
                let r = Form::new("p", value)
                    .state(state)
                    .submit_on_enter(*on_enter)
                    .show_with(ui, |f| {
                        f.custom(Probe::KEYS.qty, |ui, c| {
                            c.edit(|v| {
                                if enter {
                                    *v = 42;
                                }
                                let r = ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover());
                                (r, Interaction::commit().submit(enter))
                            })
                        });
                    });
                if r.submitted {
                    *submitted = Some(value.qty);
                }
            },
            (FormState::default(), Probe::default(), on_enter, false, None),
        );
        h.run();
        h.state_mut().value.3 = true;
        h.run();
        h.state().value.4
    };
    assert_eq!(
        run(false),
        None,
        "Enter submits only through a submit control by default"
    );
    assert_eq!(run(true), Some(42), "the typed value is in when the dialog acts");
}

#[test]
fn focus_stays_with_an_item_a_sorted_list_moves() {
    thread_local! {
        // (stored index, widget id, top) of each stop shown.
        static STOPS: RefCell<Vec<(usize, egui::Id, f32)>> = const { RefCell::new(Vec::new()) };
    }
    let mut h = harness(
        |ui, (state, value): &mut (FormState, Ramp)| {
            STOPS.with_borrow_mut(Vec::clear);
            Form::new("r", value).state(state).show_with(ui, |f| {
                f.list(Ramp::KEYS.stops, |f, item| {
                    let index = item.index();
                    f.custom(Stop::KEYS.at, |ui, ctx| {
                        let id = ui.make_persistent_id(ctx.salt().key());
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 10.0), egui::Sense::hover());
                        let r = ui.interact(rect, id, egui::Sense::click());
                        STOPS.with_borrow_mut(|s| s.push((index, r.id, r.rect.top())));
                        r
                    });
                });
            });
        },
        (
            FormState::default(),
            Ramp {
                stops: vec![Stop { at: 0.2 }, Stop { at: 1.0 }, Stop { at: 0.5 }],
            },
        ),
    );
    h.run();
    let of = |stored: usize| STOPS.with_borrow(|s| s.iter().find(|(i, ..)| *i == stored).copied().unwrap());
    let (_, id, top) = of(1);
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    h.state_mut().value.1.stops[1].at = 0.0;
    h.run();
    let (_, moved, moved_top) = of(1);
    assert!(moved_top < top, "stop 1 moved up the list");
    assert_eq!(moved, id, "same widget");
    assert_eq!(h.ctx.memory(egui::Memory::focused), Some(id), "focus followed it");
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
struct Ramp {
    #[form(list, sort_by = Stop::by_position)]
    stops: Vec<Stop>,
}

impl Stop {
    fn by_position(a: &Self, b: &Self) -> std::cmp::Ordering {
        a.at.total_cmp(&b.at)
    }
}

#[test]
fn a_list_shows_in_another_order_than_stored_and_edits_hit_the_stored_item() {
    thread_local! {
        static ORDER: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }
    // (remove the item shown first, edits)
    type App = (FormState, Ramp, bool, Vec<RampEdit>);
    let mut h = harness(
        |ui, (state, value, remove_first, edits): &mut App| {
            ORDER.with_borrow_mut(Vec::clear);
            let remove = std::mem::take(remove_first);
            let r = Form::new("r", value).state(state).show_with(ui, |f| {
                f.list(Ramp::KEYS.stops, |f, item| {
                    let first = ORDER.with_borrow_mut(|o| {
                        o.push(item.index());
                        o.len() == 1
                    });
                    item.move_to(0);
                    if remove && first {
                        item.remove();
                    }
                    f.custom(Stop::KEYS.at, |ui, _| {
                        ui.allocate_response(egui::Vec2::ZERO, egui::Sense::hover())
                    });
                });
            });
            edits.extend(r.edits);
        },
        (
            FormState::default(),
            Ramp {
                stops: vec![Stop { at: 0.8 }, Stop { at: 0.2 }, Stop { at: 0.5 }],
            },
            false,
            Vec::new(),
        ),
    );
    h.run();
    assert_eq!(
        ORDER.with_borrow(Clone::clone),
        [1, 2, 0],
        "shown by position, stored indices"
    );
    assert!(h.state().value.3.is_empty(), "no moves in a sorted list");

    h.state_mut().value.2 = true;
    h.run();
    assert_eq!(
        h.state().value.3,
        [RampEdit::Stops(ListEdit::Removed { index: 1 })],
        "the stored index of the item shown first"
    );
    assert_eq!(h.state().value.1.stops, [Stop { at: 0.8 }, Stop { at: 0.5 }]);
}
