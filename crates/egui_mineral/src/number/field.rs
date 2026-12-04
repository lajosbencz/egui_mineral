use egui::{Align, Context, CursorIcon, Event, Id, MouseWheelUnit, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};

use super::{NumberEdit, NumberPass, NumberRef, NumberSource, ScrubRate, fraction_digits, scrub_sense};
use crate::{
    edit::{EditEvent, FieldFocus},
    i18n::{Direction, DirectionExt as _, I18n},
    input::button_steps,
    kit::state::TempState,
    layout::Constraints,
    range::{self, Numeric, RangeModel, Track},
    semantic::{KeyedSalt, StableId},
    text::{TextChrome, TextDress, TextField, TextFieldOutput},
    widget::{Composite, MineralUi, SizeExt as _, WidgetResponse},
};

/// Step buttons of a stylekit's [`NumberField`].
pub trait NumberChrome: TextChrome {
    /// Default of [`NumberField::commit_on_submit`].
    const NUMBERS_COMMIT_ON_SUBMIT: bool = false;

    /// Where the step buttons go for a field in `style`.
    fn step_layout(ui: &MineralUi<'_, Self>, style: &Self::TextStyle) -> StepLayout;

    /// Shows one step button in `button.rect`; the field steps per [`button_steps`] of the response.
    fn step_button(ui: &mut MineralUi<'_, Self>, button: StepButton<'_, Self>) -> Response;
}

/// Placement of the step buttons of a [`NumberField`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum StepLayout {
    /// Decrement before the field, increment after it, `gap` apart, centered on the container.
    Beside {
        /// Button footprint.
        size: Vec2,
        /// Space between a button and the field.
        gap: f32,
    },
    /// Increment above decrement in a column at the container's end, each `height` tall at its edge; the
    /// field reserves the room ([`TextPurpose::Steps`](crate::text::TextPurpose::Steps)).
    Inside {
        /// Column width.
        width: f32,
        /// Button height.
        height: f32,
    },
}

/// One step button for [`NumberChrome::step_button`].
#[derive(Debug)]
#[non_exhaustive]
pub struct StepButton<'s, K: TextChrome> {
    /// Placement on screen.
    pub rect: Rect,
    /// Identity, a child of the field's.
    pub salt: KeyedSalt,
    /// Agent key.
    pub key: StableId,
    /// Accessible name, e.g. "Increase".
    pub name: &'s str,
    /// Increment; `false` decrement.
    pub up: bool,
    /// Disabled field, or value already at the bound this button moves to.
    pub disabled: bool,
    /// Kit look of the field.
    pub style: &'s K::TextStyle,
}

/// Events of [`NumberField`], read from [`WidgetResponse::output`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct NumberFieldOutput {
    /// End or flush of an edit: Enter, focus loss, a step while buffered, a scrub release,
    /// [`edit::commit_pending`](crate::edit::commit_pending), or Escape.
    pub edit: Option<EditEvent>,
    /// Last input that wrote the value, set when the bound value changed or `edit` is
    /// [`EditEvent::Committed`]: typed text apart from steps, the wheel, scrubs and AccessKit.
    /// Within one pass the order is keys, text, buttons, wheel, AccessKit, scrub.
    pub source: Option<NumberSource>,
    /// Scrub drag started this pass, e.g. to open an undo group; its release reports `edit`.
    pub scrub_started: bool,
    /// Text field id, e.g. for `Memory::request_focus`.
    pub field: Option<Id>,
    /// With [`NumberField::commit_on_submit`]: typed text not yet written to the value.
    pub pending: bool,
    /// Value of the typed text while [`Self::pending`], clamped to the range; `None` while blank.
    pub draft: Option<f64>,
    /// Typed text, a step or a scrub asked for a value outside the range this pass and got the bound,
    /// e.g. to flash the outline.
    pub clamped: bool,
}

type Parse<'a, N> = Box<dyn Fn(&str) -> Option<N> + 'a>;

/// Number field over any [`Numeric`]: a [`TextField`] with step buttons, range, locale formatting, step keys,
/// the wheel over the focused field and an optional scrub; the kit places and paints the buttons
/// ([`NumberChrome`]). Integer values step by whole numbers and round typed text.
#[must_use = "show with ui.mineral(..)"]
pub struct NumberField<'a, K: NumberChrome, N: Numeric = f64> {
    salt: KeyedSalt,
    label: String,
    value: NumberRef<'a, N>,
    range: RangeModel,
    format: Option<Box<dyn Fn(N) -> String + 'a>>,
    parse: Option<Parse<'a, N>>,
    style: K::TextStyle,
    dress: TextDress,
    disabled: bool,
    commit_on_submit: bool,
    scrub: Option<ScrubRate>,
    step_buttons: bool,
    snap_typed: bool,
    select_on_step: bool,
}

impl<K: NumberChrome, N: Numeric> std::fmt::Debug for NumberField<'_, K, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NumberField").finish_non_exhaustive()
    }
}

impl<'a, K: NumberChrome, N: Numeric> NumberField<'a, K, N> {
    /// `label` is the field label; `range` sets bounds and step; `value` is the bound number. Agent keys
    /// `<id_salt>-field`, `<id_salt>-decrement` and `<id_salt>-increment`.
    pub fn new(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        range: impl Into<RangeModel>,
        value: &'a mut N,
    ) -> Self {
        Self::bound(id_salt, label, range, NumberRef::Value(value))
    }

    /// [`Self::new`] over a value that may be blank: clearing the text binds `None`, and the first step or
    /// scrub from blank lands on the in-range value nearest 0.
    pub fn optional(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        range: impl Into<RangeModel>,
        value: &'a mut Option<N>,
    ) -> Self {
        Self::bound(id_salt, label, range, NumberRef::Optional(value))
    }

    fn bound(
        id_salt: impl Into<KeyedSalt>,
        label: impl Into<String>,
        range: impl Into<RangeModel>,
        value: NumberRef<'a, N>,
    ) -> Self {
        Self {
            salt: id_salt.into(),
            label: label.into(),
            value,
            range: range.into().for_numeric::<N>(),
            format: None,
            parse: None,
            style: K::TextStyle::default(),
            dress: TextDress::default(),
            disabled: false,
            commit_on_submit: K::NUMBERS_COMMIT_ON_SUBMIT,
            scrub: None,
            step_buttons: true,
            snap_typed: true,
            select_on_step: false,
        }
    }

    crate::text::dress_setters!();
    crate::text::dress_setters!(value);

    /// `false` keeps typed values off the step grid, only clamped, and shows the value's own digits: `0.123`
    /// with step 0.01 stays 0.123. Steps and scrubs still land on the grid. Default `true`.
    pub fn snap_typed(mut self, snap_typed: bool) -> Self {
        self.snap_typed = snap_typed;
        self
    }

    /// Display text of the value; default the locale number format at the range's fraction digits (else the
    /// step's or increment's decimals; the value's own digits without [`Self::snap_typed`]).
    pub fn format(mut self, format: impl Fn(N) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Number typed text stands for, the inverse of [`Self::format`]; default the locale number format.
    /// `None` keeps the previous value.
    pub fn parse(mut self, parse: impl Fn(&str) -> Option<N> + 'a) -> Self {
        self.parse = Some(Box::new(parse));
        self
    }

    /// Greys out the field; text and step buttons are inert.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Typed text reaches the bound value on Enter, focus loss or
    /// [`edit::commit_pending`](crate::edit::commit_pending) instead of live; steps (buttons, keys, wheel,
    /// AccessKit) apply at once either way. Escape restores the value from before the edit in both modes.
    /// Default [`NumberChrome::NUMBERS_COMMIT_ON_SUBMIT`].
    pub fn commit_on_submit(mut self, commit_on_submit: bool) -> Self {
        self.commit_on_submit = commit_on_submit;
        self
    }

    /// Dragging the unfocused text with a mouse scrubs the value at `rate` ([`ScrubRate::Extent`]: the text
    /// width spans the range); Shift alone is 10x finer, Ctrl (Cmd on macOS) alone 10x coarser. A click still
    /// focuses the text; touch drags scroll. Scrubbing applies like a step and reports one `edit` at release.
    pub fn scrub(mut self, rate: ScrubRate) -> Self {
        self.scrub = Some(rate);
        self
    }

    /// Selects the whole text after a step of the focused field (keys, buttons, wheel), so typing replaces
    /// it; default `false`.
    pub fn select_on_step(mut self, select_on_step: bool) -> Self {
        self.select_on_step = select_on_step;
        self
    }

    /// `false` drops the step buttons; keys, the wheel over the focused field, AccessKit and scrub still step.
    pub fn step_buttons(mut self, step_buttons: bool) -> Self {
        self.step_buttons = step_buttons;
        self
    }

    /// Replaces the `<id_salt>` agent key prefix.
    pub fn agent_key(mut self, key: impl Into<StableId>) -> Self {
        self.salt = self.salt.with_key(key.into());
        self
    }

    fn text(&self, i18n: &I18n, v: f64) -> String {
        match &self.format {
            Some(f) => f(range::to_numeric(v)),
            None => i18n
                .format()
                .number_lossy(v, self.snap_typed.then(|| fraction_digits(&self.range)).flatten()),
        }
    }

    fn field<'t>(&'t self, text: &'t mut String, v: Option<f64>, inside: bool) -> TextField<'t, K> {
        TextField::new(self.salt.child("field"), self.label.clone(), text)
            .style(self.style.clone())
            .dress(self.dress.clone())
            .disabled(self.disabled)
            // Arrows step the value and Escape cancels, so the editor keeps them.
            .event_filter(egui::EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            })
            .agent_key(StableId::of(&self.salt, "field"))
            .spin(Some(self.range.numeric(v.unwrap_or_else(|| self.range.snap(0.0)))))
            .steps(inside)
    }

    fn step_button(&self, ui: &mut MineralUi<'_, K>, rect: Rect, up: bool, v: Option<f64>) -> Response {
        let (salt, key, at_end) = if up {
            ("inc", "increment", v.is_some_and(|v| v >= self.range.max()))
        } else {
            ("dec", "decrement", v.is_some_and(|v| v <= self.range.min()))
        };
        let name = ui.i18n().tr(if up {
            crate::i18n::msg::NUMBER_INCREMENT
        } else {
            crate::i18n::msg::NUMBER_DECREMENT
        });
        K::step_button(
            ui,
            StepButton {
                rect,
                salt: self.salt.child(salt),
                key: StableId::of(&self.salt, key),
                name: &name,
                up,
                disabled: self.disabled || at_end,
                style: &self.style,
            },
        )
    }

    // The field and its step buttons per `layout`; `at` is the base id, the scrub sense and the value.
    fn show(
        &self,
        ui: &mut MineralUi<'_, K>,
        field: TextField<'_, K>,
        layout: Option<StepLayout>,
        constraints: Constraints,
        (base, scrub_sense, v): (Id, Option<Sense>, Option<f64>),
    ) -> Shown {
        let dir = ui.i18n().direction();
        let rt = ui.rt();
        match layout {
            Some(StepLayout::Beside { size, gap }) => {
                let row = Row::new(ui, &field, constraints, size, gap);
                let inner = ui.allocate_ui_with_layout(
                    vec2(row.total, row.height),
                    dir.row().with_cross_align(Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        let cell = |ui: &mut Ui| {
                            let rect = ui.allocate_space(vec2(size.x, row.height)).1;
                            Rect::from_min_size(rect.min + vec2(0.0, row.center - size.y / 2.0), size)
                        };
                        let dec_rect = cell(ui);
                        let out = ui
                            .allocate_ui_with_layout(vec2(row.field_w, row.height), dir.column(), |ui| {
                                ui.add_space(row.field_top);
                                rt.ui(ui).mineral(field.preferred_width(row.field_w))
                            })
                            .inner;
                        // Over the text edit, so it takes presses until the field has focus.
                        let scrub =
                            scrub_sense.map(|s| scrub_handle(&rt.ui(ui), out.zones().visual, base.with("scrub"), s));
                        let inc_rect = cell(ui);
                        (dec_rect, out, inc_rect, scrub)
                    },
                );
                let (dec_rect, out, inc_rect, scrub) = inner.inner;
                let dec = self.step_button(ui, dec_rect, false, v);
                let inc = self.step_button(ui, inc_rect, true, v);
                Shown {
                    field: out,
                    dec: Some(dec),
                    inc: Some(inc),
                    scrub,
                    row: inner.response,
                }
            }
            Some(StepLayout::Inside { width, height }) => {
                let out = ui.mineral(field.constrain(constraints));
                let visual = out.zones().visual;
                let column = column(visual, width, dir);
                let text = match dir {
                    Direction::Ltr => Rect::from_min_max(visual.min, Pos2::new(column.left(), visual.bottom())),
                    Direction::Rtl => Rect::from_min_max(Pos2::new(column.right(), visual.top()), visual.max),
                };
                let scrub = scrub_sense.map(|s| scrub_handle(ui, text, base.with("scrub"), s));
                let up = Rect::from_min_size(column.min, vec2(width, height));
                let down = Rect::from_min_size(Pos2::new(column.left(), column.bottom() - height), vec2(width, height));
                let inc = self.step_button(ui, up, true, v);
                let dec = self.step_button(ui, down, false, v);
                let row = out.response().clone();
                Shown {
                    field: out,
                    dec: Some(dec),
                    inc: Some(inc),
                    scrub,
                    row,
                }
            }
            None => {
                let out = ui.mineral(field.constrain(constraints));
                let scrub = scrub_sense.map(|s| scrub_handle(ui, out.zones().visual, base.with("scrub"), s));
                let row = out.response().clone();
                Shown {
                    field: out,
                    dec: None,
                    inc: None,
                    scrub,
                    row,
                }
            }
        }
    }

    // Input of an enabled field: text, buttons, wheel, AccessKit, scrub, then the commit; `keys` stepped
    // before the layout.
    fn react(
        &self,
        ui: &MineralUi<'_, K>,
        pass: &mut NumberPass<'_>,
        p: &Shown,
        (wheel_id, focused, keys): (Id, bool, bool),
        event: &mut Option<EditEvent>,
    ) -> Reaction {
        let ctx = ui.ctx();
        let field = p.field.response().id;
        if p.field.changed() {
            match &self.parse {
                Some(parse) => pass.apply_text_with(|t| parse(t).map(N::to_f64)),
                None => pass.apply_text(ui.i18n().format().as_ref()),
            };
        }
        let presses = |b: &Option<Response>| b.as_ref().map_or(0, |b| i64::from(button_steps(ui.core(), b, b.id)));
        let wheel = wheel_steps(ctx, wheel_id, focused && p.field.response().contains_pointer());
        let buttons_or_wheel = apply_steps(pass, presses(&p.inc) - presses(&p.dec), wheel);
        let stepped = keys | buttons_or_wheel | pass.accesskit(ui.core(), field);
        let extent = p.scrub.as_ref().map_or(1.0, |h| h.rect.width());
        let scrubbed = pass.scrub(p.scrub.as_ref(), extent, Track::horizontal(ui.i18n().direction()));
        if p.scrub.as_ref().is_some_and(Response::clicked) {
            ctx.memory_mut(|m| m.request_focus(field));
        }
        let flush = pass.commit_requested(ctx);
        let blurred = !ctx.memory(|m| m.has_focus(field)) && !pass.scrubbing();
        if event.is_none() && (blurred || flush || (stepped && self.commit_on_submit)) {
            *event = pass.commit();
        }
        if self.select_on_step && (keys || buttons_or_wheel) {
            crate::edit::select_all(ctx, field, pass.text_mut());
        }
        Reaction { stepped, scrubbed }
    }
}

impl<K: NumberChrome, N: Numeric> Composite for NumberField<'_, K, N> {
    type Kit = K;
    type Output = NumberFieldOutput;

    fn id_salt(&self) -> crate::semantic::Salt {
        self.salt.id_salt()
    }

    fn compose(&mut self, ui: &mut MineralUi<'_, K>, constraints: Constraints) -> WidgetResponse<NumberFieldOutput> {
        let ctx = ui.ctx().clone();
        let base = ui.make_persistent_id(self.salt.id_salt());
        let edit_key = base.with("edit-id");
        let edit_id = EditId::try_load(&ctx, edit_key).map(|e| e.0);
        let state_id = base.with("edit");
        let i18n = ui.i18n();
        let fmt = |v: f64| self.text(i18n, v);
        let before = self.value.get();
        let focused = edit_id.is_some_and(|id| ctx.memory(|m| m.has_focus(id)));
        let escape = !self.disabled && edit_id.is_some_and(|id| crate::kit::layer::consume_escape_from(&ctx, id));
        let mut edit = NumberEdit::load_or(&ctx, state_id, || NumberEdit::new(self.range, before, fmt));
        edit.set_snap(self.snap_typed);
        edit.set_scrub_rate(self.scrub.unwrap_or_default());
        // An Escape pass keeps the edit open so it cancels instead of committing on blur.
        let mut pass = edit.begin(self.range, &self.value, FieldFocus::of(focused || escape), &fmt);
        let keys = focused && !self.disabled && pass.consume_step_keys(&ctx);
        let mut event = escape.then(|| cancel_edit(&ctx, &mut pass, edit_id)).flatten();
        let v = pass.value();
        let scrub_sense = (self.scrub.is_some() && !self.disabled && !focused)
            .then(|| scrub_sense(&ui.pass_input()))
            .flatten();
        let layout = self.step_buttons.then(|| K::step_layout(ui, &self.style));
        let inside = matches!(layout, Some(StepLayout::Inside { .. }));
        let field = self.field(pass.text_mut(), v, inside);

        let shown = self.show(ui, field, layout, constraints, (base, scrub_sense, v));
        let Reaction { stepped, scrubbed } = if self.disabled {
            Reaction::default()
        } else {
            self.react(ui, &mut pass, &shown, (base.with("wheel"), focused, keys), &mut event)
        };
        let (source, clamped) = (pass.source(), pass.clamped());
        let write = !self.commit_on_submit || stepped || scrubbed || event.is_some();
        // The row response: the field's own `changed` flag also fires on unparsed text.
        let changed = edit.finish(&mut self.value, write);
        let pending = edit.editing() && edit.value() != self.value.get();
        let draft = edit.value().filter(|_| pending);
        edit.store(&ctx, state_id);
        let field_id = shown.field.response().id;
        EditId(field_id).store(&ctx, edit_key);
        let output = NumberFieldOutput {
            edit: event,
            source: (changed || event == Some(EditEvent::Committed))
                .then_some(source)
                .flatten(),
            scrub_started: !self.disabled && shown.scrub.as_ref().is_some_and(Response::drag_started),
            field: Some(field_id),
            clamped: clamped && !self.disabled,
            pending,
            draft,
        };
        WidgetResponse::new(shown.row, output).with_changed(changed)
    }
}

// Row of a `StepLayout::Beside` field: the buttons center on the container; the field moves down when they would
// overhang its top.
struct Row {
    total: f32,
    field_w: f32,
    field_top: f32,
    center: f32,
    height: f32,
}

impl Row {
    fn new<K: TextChrome>(
        ui: &MineralUi<'_, K>,
        field: &TextField<'_, K>,
        c: Constraints,
        size: Vec2,
        gap: f32,
    ) -> Self {
        let probe = field.metrics(ui, c.max.x);
        let total = if probe.fill_width && c.max.x.is_finite() {
            c.max.x
        } else {
            c.constrain(vec2(probe.size.x, 0.0)).x
        };
        // Two digits between the text insets.
        let min_field = probe.text.left + probe.text.right + 2.0 * probe.format.font_id.size;
        let field_w = (total - 2.0 * (size.x + gap)).max(min_field);
        let m = field.metrics(ui, field_w);
        let container = m.size.y;
        let half = size.y / 2.0;
        let field_top = (half - m.margin.top - container / 2.0).max(0.0);
        let center = field_top + m.margin.top + container / 2.0;
        let outer = m.margin.top + container + m.margin.bottom;
        Self {
            total,
            field_w,
            field_top,
            center,
            height: (field_top + outer).max(center + half),
        }
    }
}

fn column(visual: Rect, width: f32, dir: Direction) -> Rect {
    match dir {
        Direction::Ltr => Rect::from_min_max(Pos2::new(visual.right() - width, visual.top()), visual.max),
        Direction::Rtl => Rect::from_min_max(visual.min, Pos2::new(visual.left() + width, visual.bottom())),
    }
}

#[derive(Clone, Copy)]
struct EditId(Id);

impl TempState for EditId {}

fn cancel_edit(ctx: &Context, pass: &mut NumberPass<'_>, edit_id: Option<Id>) -> Option<EditEvent> {
    if let Some(id) = edit_id {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    pass.cancel()
}

struct Shown {
    field: WidgetResponse<TextFieldOutput>,
    dec: Option<Response>,
    inc: Option<Response>,
    scrub: Option<Response>,
    row: Response,
}

#[derive(Default)]
struct Reaction {
    stepped: bool,
    scrubbed: bool,
}

fn apply_steps(pass: &mut NumberPass<'_>, buttons: i64, wheel: i64) -> bool {
    let mut stepped = false;
    for (steps, source) in [(buttons, NumberSource::Step), (wheel, NumberSource::Wheel)] {
        if steps != 0 {
            pass.step(steps, source);
            stepped = true;
        }
    }
    stepped
}

// One step per line or page notch; point deltas (trackpads) step once per `line_scroll_speed`.
// Consumes the scroll so an enclosing scroll area stays put.
fn wheel_steps(ctx: &Context, id: Id, over_focused: bool) -> i64 {
    if !over_focused {
        return 0;
    }
    let line = ctx.options(|o| o.input_options.line_scroll_speed);
    let mut acc = Vec2::load(ctx, id).y;
    let mut steps = 0;
    ctx.input_mut(|i| {
        for e in &i.events {
            if let Event::MouseWheel { unit, delta, .. } = e {
                let dy = match unit {
                    MouseWheelUnit::Point => {
                        acc += delta.y;
                        let whole = if acc.abs() >= line { acc } else { 0.0 };
                        acc -= whole;
                        whole
                    }
                    MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y,
                };
                // Positive y moves content down: wheel up, increment.
                steps += i64::from(dy > 0.0) - i64::from(dy < 0.0);
            }
        }
        i.smooth_scroll_delta = Vec2::ZERO;
    });
    Vec2::new(0.0, acc).store(ctx, id);
    steps
}

fn scrub_handle<K>(ui: &MineralUi<'_, K>, rect: Rect, id: Id, sense: Sense) -> Response {
    let mut handle = ui.interact(rect, id, sense);
    ui.pass_input().tap_on(&mut handle);
    if handle.hovered() || handle.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    handle
}
