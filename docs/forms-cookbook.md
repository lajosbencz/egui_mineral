# Forms cookbook

One recipe per task, against the rows of [form capabilities](forms-capabilities.md). Each names the test that
pins it, in [`crates/egui_mineral/src/form/capabilities.rs`](../crates/egui_mineral/src/form/capabilities.rs)
unless stated. `#[derive(Form)]` types below are the app's own.

## Name a field without drawing its label

A search box, a unit after a number, a field under a heading that already names it:

```rust,ignore
f.hidden_label().show(Find::KEYS.query);
```

`view!`: `HiddenLabel, p.query`. The field takes no label column or table heading; screen readers and agents
still get its label as its name. Test: `accessible_name_without_a_drawn_label`, kits
`a_hidden_label_names_the_field_without_drawing_it`.

## Span a row across a label grid

A full-width check box starts at the row's edge and draws its own label, as Qt's `QFormLayout::addRow(widget)`.

```rust,ignore
f.within(LabelGrid::new("panel"), |f| {
    f.show(Panel::KEYS.width);
    f.cell(Cell::new().span(2)).show(Panel::KEYS.enabled);
});
```

`view!`: `p.enabled { cell.span: 2 }`. Test: `a_label_grid_row_spanning_both_columns`.

## Give a row its own least height

A read-out among editors, one text line high while the grid keeps its editor height:

```rust,ignore
f.cell(Cell::new().min_height(18.0)).labelled("Length", |f| { f.text(len, TextRole::Body); });
```

`view!`: `cell.min_height: 18.0` among the element's props. In a `Table` row the tallest cell's applies. Test:
`a_row_with_its_own_least_height`.

## Grey a disabled field's label

Nothing to do: `FormUi::enabled(false, ..)` and a disabled spec grey the label a `LabelGrid` draws with the
field, also under `FormUi::labelled`. Custom placements read `FormRow::Field::disabled`. Test:
`a_disabled_field_greys_its_label`.

## Label undo steps and log changes by field

Every typed edit maps to the field it sets, the same path the form reports with it:

```rust,ignore
let r = Form::new("panel", &mut panel).show(ui, layout);
for edit in r.edits {
    let path = panel.edit_path(&edit);
    if path == Panel::KEYS.width.into() { /* "Undo Width" */ }
    let undo = panel.apply(edit); // the inverse, for the undo stack
}
```

Call `edit_path` on the value the edit applies to: keyed list items take their path from their key. Labels:
`Panel::KEYS.width.spec(&panel, &ctx).label()`. Test: `field_an_edit_sets`.

## Check and clamp values without a UI

Files, an API, tests: the declared rules run on the value alone.

```rust,ignore
let edits = project.conform(&ctx);        // numbers into range and onto their step, as typed edits
let report = project.report(&locale);     // every `check`, `required`, cross-field rule
let range = Project::KEYS.width.spec(&project, &ctx).options().range_for::<f64>();
```

`conform` keeps digits beyond a field's `decimals` (shown digits; only typing rounds to them) and turns NaN into
the in-range value nearest 0 where a `range` is declared; `NumberRange` fails NaN. Tests:
`rules_declared_once_run_without_a_ui`, `conform_keeps_stored_digits_and_replaces_nan_in_a_range`.

## Press the dialog's OK on Enter

The OK button lives outside the form; Enter in a field commits its typed text, then submits:

```rust,ignore
let r = Form::new("export", &mut export).submit_on_enter(true).submit_control(false).show(ui, layout);
if r.submitted || ok_button.clicked() { close(); }
```

An OK click that must validate first: `state.request_submit()`, then read `r.submitted` next pass. Esc: the
dialog's `ModalFocus`. Test: `enter_presses_the_default_action_after_committing_the_draft`.

## Show a list sorted, keep storing it as is

Gradient stops by position, keyframes by time, a table by a column:

```rust,ignore
#[form(list, sort_by = Stop::by_position)]
stops: Vec<Stop>,
```

Or per pass, e.g. the column a table header picked: `f.list(Ramp::KEYS.stops.sorted_by(by_color), ..)`. Edits
and `ListItem::index` stay stored indices; moves are off. `ListKey::display_order(&items)` gives the order for the
app's own drawing. Focus and drafts stay with an item the sort moves, as the stored `Vec` keeps its order; an app
that re-sorts the `Vec` itself keys the items instead (next recipe). Tests:
`a_list_shows_in_another_order_than_stored_and_edits_hit_the_stored_item`,
`focus_stays_with_an_item_a_sorted_list_moves`.

## Keep item state across re-sorts of the stored list

When the app re-sorts the `Vec` itself, key the items so focus and drafts follow them:

```rust,ignore
#[form(list, key = Member::id)]
members: Vec<Member>,
```

## Check every translation at compile time

```rust,ignore
egui_mineral::i18n::messages!(
    mod msg = "locales/en-US.ftl",
    locales = ["locales/de-DE.ftl", "locales/fr-FR.ftl"],
);
// msg::CATALOG, msg::TRANSLATIONS
```

A translation lacking a message, defining a stale one or using an unknown argument fails the build. Test: the
`messages` doc examples in `egui_mineral_model::i18n`.

## Focus the first invalid field

```rust,ignore
if let Some(path) = &r.first_invalid {
    if let Some(id) = r.field_id(path) { ui.memory_mut(|m| m.request_focus(id)); }
}
```

## Show what is typed but not committed

`r.pending` is the draft as the typed edit its commit would report; preview it, or apply it when the field
will not be drawn again (closing a panel). `edit::commit_pending` commits it before the next show.
