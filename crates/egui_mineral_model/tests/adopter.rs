//! Acceptance: one `#[derive(Form)]` type serves the UI, undo and saving with no hand-written bridge.

use egui_mineral_model::form::{Form, FormModel, Label, ListEdit, ValidateOn};

// A domain enum from another crate: no form impls, no salt impls.
mod domain {
    #[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
    pub(crate) enum Align {
        #[default]
        Start,
        Center,
    }
}

const ALIGNS: [(domain::Align, Label); 2] = [
    (domain::Align::Start, Label::Message("align-start")),
    (domain::Align::Center, Label::Message("align-center")),
];

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize, Form)]
#[form(defaults(commit_on_submit), edit(derive(serde::Serialize, serde::Deserialize)))]
struct Item {
    name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Form)]
#[form(defaults(commit_on_submit), edit(derive(serde::Serialize, serde::Deserialize)))]
struct Layer {
    name: String,
    #[form(choices = ALIGNS)]
    align: domain::Align,
    #[form(range = 0.0..=50.0, on = Blur)]
    gap: f64,
    #[form(list)]
    items: Vec<Item>,
    #[form(skip)]
    cache: Vec<u8>,
}

fn item(name: &str) -> Item {
    Item { name: name.to_owned() }
}

#[test]
fn edits_replay_on_the_model_and_their_inverses_undo_them() {
    let before = Layer {
        name: "a".into(),
        items: vec![item("p"), item("q"), item("r")],
        ..Layer::default()
    };
    // As a form reports them: a leaf set, an item edit and a removal in one pass, a move, an insert.
    let edits = vec![
        LayerEdit::Align(domain::Align::Center),
        LayerEdit::Gap(12.5),
        LayerEdit::Items(ListEdit::Item {
            index: 2,
            edit: ItemEdit::Name("s".into()),
        }),
        LayerEdit::Items(ListEdit::Removed { index: 0 }),
        LayerEdit::Items(ListEdit::Moved { from: 1, to: 0 }),
        LayerEdit::Items(ListEdit::Inserted {
            index: 2,
            item: item("t"),
        }),
    ];
    let mut model = before.clone();
    let mut undo: Vec<_> = edits.iter().cloned().filter_map(|e| model.apply(e)).collect();
    assert_eq!(
        model,
        Layer {
            name: "a".into(),
            align: domain::Align::Center,
            gap: 12.5,
            items: vec![item("s"), item("q"), item("t")],
            cache: Vec::new(),
        }
    );
    while let Some(inverse) = undo.pop() {
        model.apply(inverse);
    }
    assert_eq!(model, before, "undo restores the removed item too");

    let json = serde_json::to_string(&edits).unwrap_or_default();
    let saved: Vec<LayerEdit> = serde_json::from_str(&json).unwrap_or_default();
    assert_eq!(saved, edits, "edits round-trip through serde");
}

#[test]
fn declared_metadata_is_the_single_source() {
    let layer = Layer::default();
    let gap = Layer::KEYS.gap.spec(&layer, &());
    let range = gap
        .options()
        .range
        .unwrap_or_else(|| egui_mineral_model::range::RangeModel::new(0.0, 0.0));
    assert_eq!(
        (range.min(), range.max()),
        (0.0, 50.0),
        "Normalize reads the declared range"
    );
    assert_eq!(gap.validates_on(), ValidateOn::Blur);
    assert!(
        gap.commits_on_submit(),
        "the type default holds unless a field overrides it"
    );
    assert!(Layer::KEYS.name.spec(&layer, &()).commits_on_submit());
    assert!(Layer::KEYS.align.spec(&layer, &()).commits_on_submit());
    assert_eq!(Layer::KEYS.align.spec(&layer, &()).options().items().len(), 2);
}
