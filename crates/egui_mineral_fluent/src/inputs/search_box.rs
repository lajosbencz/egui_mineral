use egui::Rect;
use egui_mineral::{
    kit::{self, state::TempState},
    layout::Constraints,
    semantic::{AgentKey, KeyedSalt},
    widget::{Composite, MineralUi, SizeExt as _, WidgetResponse},
};

use super::text_field::{TextField, TextFieldStyle};
use super::textbox::{FieldOutput, InputAppearance};
use crate::{Fluent, FluentExt as _, Size, msg, spec::defaults::search_box as sb};

// Field rect of the last pass, to keep the dismiss button through the press that takes focus off the text.
#[derive(Clone, Copy)]
struct LastRect(Rect);

impl Default for LastRect {
    fn default() -> Self {
        Self(Rect::NOTHING)
    }
}

impl TempState for LastRect {}

/// Fluent `SearchBox`: a [`TextField`] with a search icon and a dismiss button that clears the text while focused;
/// Escape clears it too.
#[derive(Debug)]
#[must_use = "show with ui.mineral(..)"]
pub struct SearchBox<'a> {
    salt: KeyedSalt,
    key: AgentKey,
    label: String,
    value: &'a mut String,
    style: TextFieldStyle,
    placeholder: Option<String>,
    disabled: bool,
}

impl<'a> SearchBox<'a> {
    /// `label` is the accessible name; agent key `<id_salt>-search-box`, dismiss button
    /// `<id_salt>-search-box-trailing`.
    pub fn new(id_salt: impl Into<KeyedSalt>, label: impl Into<String>, value: &'a mut String) -> Self {
        Self {
            salt: id_salt.into(),
            key: egui_mineral::agent_key!("search-box"),
            label: label.into(),
            value,
            style: TextFieldStyle::default(),
            placeholder: None,
            disabled: false,
        }
    }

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

    crate::widget::setters! {
        /// Greys out the field and ignores input.
        disabled
    }

    crate::widget::setters! {
        /// Replaces the `<id_salt>-search-box` agent key.
        agent_key(key)
    }
}

impl Composite for SearchBox<'_> {
    type Kit = Fluent;
    type Output = FieldOutput;

    kit::widget_meta!(salt);

    fn compose(&mut self, ui: &mut MineralUi<'_, Fluent>, constraints: Constraints) -> WidgetResponse<FieldOutput> {
        let ctx = ui.ctx().clone();
        let base = ui.make_persistent_id(self.salt.id_salt());
        let field_salt = self.salt.child("field");
        let edit_id = ui.make_persistent_id(field_salt.id_salt()).with("edit");
        let focused = ctx.memory(|m| m.has_focus(edit_id));
        let escape = !self.disabled && kit::layer::consume_escape_from(&ctx, edit_id);
        if escape {
            self.value.clear();
        }
        let last = LastRect::load(&ctx, base).0;
        let pressing = ctx.input(|i| {
            (i.pointer.primary_down() || i.pointer.primary_released())
                && i.pointer.interact_pos().is_some_and(|p| last.contains(p))
        });
        let dismiss = !self.disabled && !self.value.is_empty() && (focused || pressing);
        let mut field = TextField::new(field_salt, self.label.clone(), &mut *self.value)
            .style(self.style)
            .label_visible(false)
            .icon(ui.icons().search)
            .search(true)
            .disabled(self.disabled)
            .agent_key(self.key.id(&self.salt));
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p.clone());
        }
        if dismiss {
            field = field.trailing_icon(ui.icons().dismiss, crate::tr(ui.i18n(), msg::SEARCH_CLEAR));
        }
        let bound = constraints.intersect(Constraints::loose(egui::vec2(sb::MAX_WIDTH, f32::INFINITY)));
        let out = ui.mineral(field.constrain(bound));
        LastRect(out.zones().visual).store(&ctx, base);
        let o = *out.output();
        let mut changed = out.changed() || escape;
        if o.trailing_clicked {
            self.value.clear();
            changed = true;
            ctx.memory_mut(|m| m.request_focus(edit_id));
        }
        let output = FieldOutput {
            submitted: o.submitted,
            blurred: o.blurred,
            edit: None,
            pending: false,
        };
        let mut response = out.into_response();
        if changed && !response.changed() {
            response.mark_changed();
        }
        WidgetResponse::new(response, output).with_changed(changed)
    }
}
