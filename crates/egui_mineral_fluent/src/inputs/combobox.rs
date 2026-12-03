use egui_mineral::select::ItemKey;
use std::collections::HashSet;

use egui::{Rect, vec2};
use egui_mineral::{
    combobox::{ComboItem, ComboKind, ComboList, combo_items},
    kit::{self, state::TempState},
    layout::Constraints,
    select::Selection,
    semantic::{AgentKey, KeyedSalt},
    widget::{Composite, MineralUi, SizeExt as _, WidgetResponse},
};

use super::field::Validation;
use super::listbox::{self, Entry, Flat, View};
use super::text_field::{TextField, TextFieldStyle};
use super::textbox::{FieldOutput, InputAppearance};
use super::value::{self, ListState, selected_text};
use crate::{Fluent, FluentExt as _, Size, msg, spec::defaults::combobox as cb};
use egui_mineral::kit::choice::Choice;

/// Fluent `Combobox`: an editable field opening a listbox that filters by the typed text. [`Self::multi`] over a
/// [`Selection::multiple`] makes it a multiselect.
#[derive(Debug)]
#[must_use = "show with ui.mineral(..)"]
pub struct Combobox<'a, K> {
    salt: KeyedSalt,
    key: AgentKey,
    label: String,
    entries: Vec<Entry<K>>,
    value: Choice<'a, K>,
    text: &'a mut String,
    style: TextFieldStyle,
    placeholder: Option<String>,
    before: Option<egui_mineral::icon::Icon>,
    freeform: bool,
    filter: bool,
    list_max: Option<f32>,
    invalid: bool,
    disabled: bool,
}

impl<'a, K: ItemKey> Combobox<'a, K> {
    /// Selects the option whose value equals `selected`; `label` is the accessible name; `text` is the typed
    /// value. Agent key `<id_salt>-combobox`.
    pub fn new(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        selected: &'a mut K,
        text: &'a mut String,
    ) -> Self {
        Self::with(id_salt.into(), label.into(), Choice::new(selected), text)
    }

    /// [`Self::new`] that selects no option while `selected` is `None`.
    pub fn optional(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        selected: &'a mut Option<K>,
        text: &'a mut String,
    ) -> Self {
        Self::with(id_salt.into(), label.into(), Choice::optional(selected), text)
    }

    /// Binds the values of the chosen options; a [`Selection::multiple`] makes it a multiselect.
    pub fn multi(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        selection: &'a mut Selection<K>,
        text: &'a mut String,
    ) -> Self
    where
        K: Ord,
    {
        Self::with(id_salt.into(), label.into(), Choice::multi(selection), text)
    }

    listbox::entry_setters!();

    fn with(salt: KeyedSalt, label: String, value: Choice<'a, K>, text: &'a mut String) -> Self {
        Self {
            salt,
            key: egui_mineral::agent_key!("combobox"),
            label,
            entries: Vec::new(),
            value,
            text,
            style: TextFieldStyle::default(),
            placeholder: None,
            before: None,
            freeform: false,
            filter: true,
            list_max: None,
            invalid: false,
            disabled: false,
        }
    }
}

impl<K: ItemKey> Combobox<'_, K> {
    /// Default [`InputAppearance::Outline`].
    pub fn appearance(mut self, appearance: InputAppearance) -> Self {
        self.style.appearance = appearance;
        self
    }

    /// Default [`Size::Medium`].
    pub fn size(mut self, size: Size) -> Self {
        self.style.size = size;
        self
    }

    /// Hint shown while empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// `contentBefore`: icon leading the text.
    pub fn icon_before(mut self, icon: impl Into<egui_mineral::icon::Icon>) -> Self {
        self.before = Some(icon.into());
        self
    }

    /// `freeform`: typed text that matches no option stays after focus leaves.
    pub fn freeform(mut self, freeform: bool) -> Self {
        self.freeform = freeform;
        self
    }

    /// Default on: options not matching the typed text are hidden.
    pub fn filter(mut self, filter: bool) -> Self {
        self.filter = filter;
        self
    }

    pub(crate) fn list_max(mut self, max: f32) -> Self {
        self.list_max = Some(kit::sanitize::at_least(max, 0.0.., "Combobox list_max"));
        self
    }

    /// Validation state, as [`FieldContext::validation`](super::FieldContext::validation) hands it over;
    /// [`Validation::Error`] is `aria-invalid`: red border until focused.
    pub fn validation(mut self, validation: Option<Validation>) -> Self {
        self.invalid = validation == Some(Validation::Error);
        self
    }

    crate::widget::setters! {
        /// Greys out the field; the list cannot open.
        disabled
    }

    crate::widget::setters! {
        /// Replaces the `<id_salt>-combobox` agent key.
        agent_key(key)
    }

    // Options matching the typed text, as the `combobox` model ranks them.
    fn visible(&self, filtering: bool) -> HashSet<usize> {
        let all = Flat::new(&self.entries, &|_, _| true);
        let labels: Vec<&str> = all.options.iter().map(|o| o.text.as_str()).collect();
        let query = if filtering { self.text.as_str() } else { "" };
        combo_items(query, labels)
            .into_iter()
            .filter_map(|item| match item {
                ComboItem::Option { index, .. } => all.positions.get(index).copied(),
                _ => None,
            })
            .collect()
    }
}

impl<K: ItemKey> Combobox<'_, K> {
    fn popup(
        &self,
        ui: &mut MineralUi<'_, Fluent>,
        trigger: &egui::Response,
        visual: Rect,
        flat: &Flat<'_, K>,
        st: &mut ListState,
        moved: bool,
    ) -> (Option<usize>, bool) {
        let key = self.key.id(&self.salt);
        let selected = |o: &listbox::Item<K>| self.value.contains(&o.value);
        let shown = listbox::show(
            ui,
            self.salt.child("popup"),
            trigger,
            visual,
            &key,
            &self.label,
            &View {
                flat,
                multiselect: !self.value.is_single(),
                selected: &selected,
                active: st.combo.active(),
                scroll_to_active: moved,
                max_height: self.list_max.unwrap_or(f32::INFINITY),
            },
        );
        st.popup = shown.layer;
        st.active_id = shown.active_id;
        (shown.clicked, shown.closed)
    }
}

pub(super) struct Click {
    pub edited: bool,
    pub chevron: bool,
    pub field: bool,
    pub focused: bool,
    pub pointer_down: bool,
}

// Opens, closes and refilters the list from pointer and edit events; `true` when the active row must scroll.
pub(super) fn toggle(st: &mut ListState, len: usize, selected: Option<usize>, c: &Click) -> bool {
    let mut moved = false;
    if c.edited {
        st.filtering = true;
        if !st.combo.is_open() {
            st.combo.open(None, len);
        }
        st.combo.set_active(None, len);
    }
    if c.chevron {
        if st.combo.is_open() {
            st.combo.close();
        } else {
            st.combo.open(selected, len);
            moved = true;
        }
    } else if c.field && !st.combo.is_open() {
        st.combo.open(selected, len);
        moved = true;
    }
    if st.combo.is_open() && !c.focused && !c.pointer_down {
        st.combo.close();
    }
    moved
}

struct Commit {
    chosen: Option<usize>,
    restore: bool,
    edited: bool,
}

fn commit<K: ItemKey>(
    value: &mut Choice<'_, K>,
    text: &mut String,
    entries: &[Entry<K>],
    st: &mut ListState,
    flat: &Flat<'_, K>,
    c: &Commit,
) -> bool {
    let multiselect = !value.is_single();
    let mut changed = c.edited;
    if let Some(i) = c.chosen
        && let Some(o) = flat.value(i)
    {
        changed |= value.set(o.value.clone());
        st.filtering = false;
        if multiselect {
            text.clear();
            st.combo.open(None, flat.len());
        } else {
            text.clone_from(&o.text);
            st.combo.close();
        }
    } else if c.restore {
        let restored = if multiselect {
            String::new()
        } else {
            selected_text(entries, value)
        };
        if *text != restored {
            *text = restored;
            changed = true;
        }
        st.filtering = false;
    }
    changed
}

impl<K: ItemKey> Composite for Combobox<'_, K> {
    type Kit = Fluent;
    type Output = FieldOutput;

    kit::widget_meta!(salt);

    fn compose(&mut self, ui: &mut MineralUi<'_, Fluent>, constraints: Constraints) -> WidgetResponse<FieldOutput> {
        let ctx = ui.ctx().clone();
        let base = ui.make_persistent_id(self.salt.id_salt());
        let state_id = base.with("list");
        let mut st = ListState::load(&ctx, state_id);
        let field_salt = self.salt.child("field");
        let edit_id = ui.make_persistent_id(field_salt.id_salt()).with("edit");
        let focused = ctx.memory(|m| m.has_focus(edit_id));

        let keep = if self.filter {
            Some(self.visible(st.filtering))
        } else {
            None
        };
        let keep_ref = keep.as_ref();
        let visible = |pos: usize, _: &listbox::Item<K>| keep_ref.is_none_or(|k| k.contains(&pos));
        let flat = Flat::new(&self.entries, &visible);
        let selected_index = flat.options.iter().position(|o| self.value.contains(&o.value));
        let enabled = |i: usize| flat.enabled(i);
        let list = ComboList::new(ComboKind::Editable, flat.len(), &enabled).selected(selected_index);
        let (mut chosen, mut moved) = (None, false);
        if focused && !self.disabled {
            (chosen, moved) = value::drive(&ctx, &mut st.combo, list);
        }

        let open = st.combo.is_open();
        let mut field = TextField::new(field_salt, self.label.clone(), &mut *self.text)
            .style(self.style)
            .label_visible(false)
            .trailing_icon(ui.icons().chevron_down, crate::tr(ui.i18n(), msg::COMBOBOX_TOGGLE))
            .invalid(self.invalid)
            .disabled(self.disabled)
            .agent_key(self.key.id(&self.salt))
            .expanded(Some(open))
            .active_descendant(st.active_id.filter(|_| open));
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p.clone());
        }
        if let Some(i) = self.before {
            field = field.icon(i);
        }
        // Unconstrained, the field takes the combobox minimum width.
        let bound = if constraints.max.x.is_finite() {
            constraints
        } else {
            constraints.intersect(Constraints::loose(vec2(cb::MIN_WIDTH, f32::INFINITY)))
        };
        let out = ui.mineral(field.constrain(bound));
        let visual: Rect = out.zones().visual;
        let o = *out.output();
        let edited = out.changed();
        if !self.disabled {
            let click = Click {
                edited,
                chevron: o.trailing_clicked,
                field: out.response().clicked(),
                focused,
                pointer_down: value::pointer_busy(&ctx),
            };
            if toggle(&mut st, flat.len(), selected_index, &click) {
                moved = true;
            }
            if click.chevron {
                ctx.memory_mut(|m| m.request_focus(edit_id));
            }
        }
        st.combo.retain_active(flat.len());

        if st.combo.is_open() && !self.disabled {
            let (clicked, closed) = self.popup(ui, out.response(), visual, &flat, &mut st, moved);
            if let Some(i) = clicked {
                chosen = Some(i);
                ctx.memory_mut(|m| m.request_focus(edit_id));
            } else if closed {
                st.combo.close();
            }
        } else {
            st.popup = None;
            st.active_id = None;
        }

        let changed = commit(
            &mut self.value,
            self.text,
            &self.entries,
            &mut st,
            &flat,
            &Commit {
                chosen,
                restore: o.blurred && !self.freeform && !value::pointer_busy(&ctx),
                edited,
            },
        );
        st.store(&ctx, state_id);
        let output = FieldOutput {
            submitted: o.submitted,
            blurred: o.blurred,
            edit: None,
            pending: false,
        };
        WidgetResponse::new(out.into_response(), output).with_changed(changed)
    }
}
