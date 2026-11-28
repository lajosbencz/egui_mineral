pub use egui_mineral_model::select::*;

/// Selection-relevant part of egui's modifier state.
pub fn modifier_keys(m: egui::Modifiers) -> ModifierKeys {
    ModifierKeys {
        shift: m.shift,
        command: m.command,
    }
}

/// [`RowInput`] of `response` this pass, from egui's press and click for the mouse and keys and from the gestures of `input`
/// for touch. Reads the press from this pass's input, not `is_pointer_button_down_on`: a fast click presses and
/// releases in one pass.
pub fn row_input(input: &crate::input::InputContext, response: &egui::Response) -> RowInput {
    let touch = input.modality == crate::input::PointerKind::Touch;
    let (modifiers, origin, space) = response.ctx.input(|i| {
        let origin = i.pointer.primary_pressed().then(|| i.pointer.press_origin()).flatten();
        (modifier_keys(i.modifiers), origin, i.key_pressed(egui::Key::Space))
    });
    let pressed = !touch && response.hovered() && origin.is_some_and(|p| response.rect.contains(p));
    let by_pointer = response.clicked_by(egui::PointerButton::Primary);
    let click = if touch && input.tapped(response).is_some() {
        Some(RowSource::Touch)
    } else if !response.clicked() || (touch && by_pointer) {
        None
    } else if by_pointer {
        Some(RowSource::Mouse)
    } else if crate::kit::interact::accesskit_requested(&response.ctx, response.id, egui::accesskit::Action::Click) {
        Some(RowSource::Assistive)
    } else if space {
        Some(RowSource::Space)
    } else {
        Some(RowSource::Enter)
    };
    RowInput {
        press: pressed.then_some(modifiers),
        click: click.map(|c| {
            let own = if c == RowSource::Assistive {
                ModifierKeys::NONE
            } else {
                modifiers
            };
            (own, c)
        }),
        long_press: input.long_pressed(response).is_some(),
    }
}

/// Ctrl/Cmd+A for the collection whose `Ui` has `scope` as its `unique_id`: bound in
/// [`Scope::Focus`](crate::shortcut::Scope::Focus) for the next pass, so it wins over app-wide bindings while focus is inside and
/// is consumed; `true` when it fired this pass. Left unbound while a text edit has focus, which keeps its own
/// select-all.
pub fn select_all_shortcut(ctx: &egui::Context, scope: egui::Id) -> bool {
    use crate::shortcut;
    let action = shortcut::ActionId::widget(scope.with("mineral::select-all"));
    if !ctx.text_edit_focused() {
        let keys = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::A);
        shortcut::bind(ctx, shortcut::Scope::Focus(scope), keys, action.clone());
    }
    shortcut::take_action(ctx, &action)
}

/// Outcome of a selection group (radio group, tabs, navigation, stepper, segmented button); built by
/// [`Choice::pick`](crate::kit::choice::Choice::pick).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SelectionResponse<K> {
    /// Group response; `mark_changed` when `changed`.
    pub response: egui::Response,
    /// Agrees with `response.changed()`: the bound value changed this frame.
    pub changed: bool,
    /// Value of the item picked this frame, also when it was already selected.
    pub selected: Option<K>,
}

impl<K> SelectionResponse<K> {
    /// Reports a pick of `selected` that changed the group's own model (e.g. [`Steps`](crate::steps::Steps)); `None`
    /// reports no pick. Groups bound to an app value use [`Choice::pick`](crate::kit::choice::Choice::pick).
    pub fn changed_to(response: egui::Response, selected: Option<K>) -> Self {
        let changed = selected.is_some();
        Self::new(response, selected, changed)
    }

    pub(crate) fn new(mut response: egui::Response, selected: Option<K>, changed: bool) -> Self {
        if changed {
            response.mark_changed();
        }
        Self {
            response,
            changed,
            selected,
        }
    }
}
