use std::sync::Arc;

use egui::{
    Color32, EventFilter, Galley, Id, Rangef, Rect, Response, TextFormat, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};

use super::{TextChrome, TextLive, TextLook, TextMetrics, TextPaint, TextPart, TextSupport};
use crate::{
    edit::{EditBuffer, EditEvent},
    i18n::{DirectionExt as _, I18n, Sides},
    icon::Icon,
    kit::{
        state::TempState as _,
        text::{BareEdit, TextSession},
    },
    layout::{Constraints, Edge, Elide, Measure},
    semantic::{self, Action, AgentKey, KeyedSalt, NumericRange, Role, SemanticNode},
    widget::{Availability, MineralUi, MineralWidget, WidgetFrame, WidgetResponse},
};

/// Decoration of a [`TextField`] besides its value, editing options and kit style; composite widgets built on
/// the field keep one and hand it over with [`TextField::dress`]. Fields match the setters of [`TextField`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TextDress {
    /// Hint shown while empty.
    pub placeholder: Option<String>,
    /// Help text below the field; replaced by an error message.
    pub supporting: Option<String>,
    /// Error state; a non-empty message replaces the supporting text.
    pub error: Option<String>,
    /// Error state without a message, e.g. one a surrounding field shows.
    pub invalid: bool,
    /// Leading icon.
    pub icon: Option<Icon>,
    /// Non-interactive trailing icon, below a trailing button or the reveal toggle.
    pub trailing_decoration: Option<Icon>,
    /// Text before the value, e.g. a currency sign.
    pub prefix: Option<String>,
    /// Text after the value, e.g. a unit.
    pub suffix: Option<String>,
    /// Character limit, with a counter below the field.
    pub max_chars: Option<usize>,
    /// `false`: the label is the accessible name only, not drawn.
    pub label_visible: bool,
    /// Marks the label as required.
    pub required: bool,
    /// Reading-order edge the value aligns to; `None` the start.
    pub text_align: Option<Edge>,
    /// Digits of the unfocused value keep one width ([`tabular_figures`](crate::kit::paint::tabular_figures)).
    pub tabular_figures: bool,
    /// Hover text.
    pub tooltip: Option<String>,
    /// Overflow of the unfocused single-line value and of the support text; `None` the value scrolls to its
    /// start and the support text follows the kit: Material elides its end, Fluent wraps.
    pub elide: Option<Elide>,
}

impl Default for TextDress {
    fn default() -> Self {
        Self {
            placeholder: None,
            supporting: None,
            error: None,
            invalid: false,
            icon: None,
            trailing_decoration: None,
            prefix: None,
            suffix: None,
            max_chars: None,
            label_visible: true,
            required: false,
            text_align: None,
            tabular_figures: false,
            tooltip: None,
            elide: None,
        }
    }
}

/// Text field over `egui::TextEdit`, painted by the kit `K` ([`TextChrome`]).
#[derive(Debug)]
#[must_use = "show with ui.mineral(..)"]
pub struct TextField<'a, K: TextChrome> {
    salt: KeyedSalt,
    key: AgentKey,
    label: String,
    value: &'a mut String,
    style: K::TextStyle,
    dress: TextDress,
    trailing: Option<(Icon, String)>,
    masked: bool,
    reveal_toggle: bool,
    revealed: bool,
    rows: usize,
    grow_rows: usize,
    disabled: bool,
    commit_on_submit: bool,
    event_filter: Option<EventFilter>,
    spin: Option<NumericRange>,
    expanded: Option<bool>,
    active_descendant: Option<Id>,
}

/// Events of [`TextField`], read from [`WidgetResponse::output`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextFieldOutput {
    /// Trailing icon clicked; see [`TextField::trailing_icon`].
    pub trailing_clicked: bool,
    /// Enter pressed as a single-line field lost focus.
    pub submitted: bool,
    /// Focus left the field.
    pub blurred: bool,
    /// End or flush of a buffered edit; always `None` without [`TextField::commit_on_submit`].
    pub edit: Option<EditEvent>,
    /// With [`TextField::commit_on_submit`]: typed text not yet written to the value.
    pub pending: bool,
}

impl<'a, K: TextChrome> TextField<'a, K> {
    /// `label` is the kit's label and the accessible name; `value` is the bound text. Agent key `<id_salt>-field`.
    pub fn new(id_salt: impl Into<KeyedSalt>, label: impl Into<String>, value: &'a mut String) -> Self {
        Self {
            salt: id_salt.into(),
            key: crate::agent_key!("field"),
            label: label.into(),
            value,
            style: K::TextStyle::default(),
            dress: TextDress::default(),
            trailing: None,
            masked: false,
            reveal_toggle: true,
            revealed: false,
            rows: 1,
            grow_rows: 0,
            disabled: false,
            commit_on_submit: false,
            event_filter: None,
            spin: None,
            expanded: None,
            active_descendant: None,
        }
    }

    /// Kit look options; default `K::TextStyle::default()`.
    pub fn style(mut self, style: K::TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Kit look options, for the kit's setters.
    pub fn style_mut(&mut self) -> &mut K::TextStyle {
        &mut self.style
    }

    /// Replaces the decoration set so far; the kit style stays.
    pub fn dress(mut self, dress: TextDress) -> Self {
        self.dress = dress;
        self
    }

    /// Hint shown while empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.dress.placeholder = Some(placeholder.into());
        self
    }

    /// Help text below the field; replaced by an error message.
    pub fn supporting(mut self, supporting: impl Into<String>) -> Self {
        self.dress.supporting = Some(supporting.into());
        self
    }

    /// Error state; a non-empty `message` replaces the supporting text.
    pub fn error(mut self, message: impl Into<String>) -> Self {
        self.dress.error = Some(message.into());
        self
    }

    /// [`Self::error`] when `Some`.
    pub fn maybe_error(mut self, message: Option<String>) -> Self {
        self.dress.error = message;
        self
    }

    /// Error state without a message, e.g. one a surrounding field shows; default `false`.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.dress.invalid = invalid;
        self
    }

    /// Leading icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.dress.icon = Some(icon.into());
        self
    }

    /// Non-interactive trailing icon, e.g. a unit or status glyph; a trailing button or the reveal toggle takes
    /// the slot instead.
    pub fn trailing_decoration(mut self, icon: impl Into<Icon>) -> Self {
        self.dress.trailing_decoration = Some(icon.into());
        self
    }

    /// Text before the value, e.g. a currency sign.
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.dress.prefix = Some(prefix.into());
        self
    }

    /// Text after the value, e.g. a unit.
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.dress.suffix = Some(suffix.into());
        self
    }

    /// Character limit, with a counter below the field.
    pub fn max_chars(mut self, max_chars: usize) -> Self {
        self.dress.max_chars = Some(max_chars);
        self
    }

    /// `false` hides the label but keeps it as the accessible name; default `true`.
    pub fn label_visible(mut self, label_visible: bool) -> Self {
        self.dress.label_visible = label_visible;
        self
    }

    /// Marks the label as required; default `false`.
    pub fn required(mut self, required: bool) -> Self {
        self.dress.required = required;
        self
    }

    /// Reading-order edge the value aligns to, edited and displayed; default [`Edge::Start`].
    pub fn text_align(mut self, text_align: Edge) -> Self {
        self.dress.text_align = Some(text_align);
        self
    }

    /// Digits of the unfocused single-line value keep one width; default `false`.
    pub fn tabular_figures(mut self, tabular_figures: bool) -> Self {
        self.dress.tabular_figures = tabular_figures;
        self
    }

    /// Hover text.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.dress.tooltip = Some(text.into());
        self
    }

    /// Overflowing text keeps this part visible: a single-line value while unfocused, and the supporting text.
    /// [`Elide::Start`] shows a path's file name. Default: the value scrolls to its start and the supporting
    /// text follows the kit: Material elides its end, Fluent wraps.
    pub fn elide(mut self, elide: Elide) -> Self {
        self.dress.elide = Some(elide);
        self
    }

    /// Trailing icon button named `label`; reports [`TextFieldOutput::trailing_clicked`]. Takes the slot of the
    /// reveal toggle.
    pub fn trailing_icon(mut self, icon: impl Into<Icon>, label: impl Into<String>) -> Self {
        self.trailing = Some((icon.into(), label.into()));
        self
    }

    /// Masks the value.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Masked single-line fields without a [`Self::trailing_icon`]: trailing button that unmasks the value;
    /// default `true`.
    pub fn reveal_toggle(mut self, reveal_toggle: bool) -> Self {
        self.reveal_toggle = reveal_toggle;
        self
    }

    /// Visible lines, at least 1; default 1, above 1 the field is multiline.
    #[track_caller]
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = crate::kit::sanitize::at_least(rows, 1.., "TextField rows");
        self
    }

    /// Lines the field grows by past [`Self::rows`] before it scrolls; default 0.
    pub fn grow_rows(mut self, grow_rows: usize) -> Self {
        self.grow_rows = grow_rows;
        self
    }

    /// Greys out the field; the text is read-only.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Edits a draft that reaches the bound value on Enter (single line), focus loss or
    /// [`edit::commit_pending`](crate::edit::commit_pending); Escape restores the value from before the edit.
    /// Off, typing writes the bound value live.
    pub fn commit_on_submit(mut self, commit_on_submit: bool) -> Self {
        self.commit_on_submit = commit_on_submit;
        self
    }

    /// Keys the editor keeps while focused; the rest move or drop focus.
    pub fn event_filter(mut self, filter: EventFilter) -> Self {
        self.event_filter = Some(filter);
        self
    }

    /// Replaces the `<id_salt>-field` agent key.
    pub fn agent_key(mut self, key: impl Into<crate::semantic::StableId>) -> Self {
        self.key = AgentKey::Custom(key.into());
        self
    }

    /// Replaces the agent key wholesale, e.g. with a composite's own.
    pub fn agent_key_from(mut self, key: AgentKey) -> Self {
        self.key = key;
        self
    }

    /// Spin button semantics over `range`, e.g. a number field: increment and decrement actions.
    pub fn spin(mut self, range: Option<NumericRange>) -> Self {
        self.spin = range;
        self
    }

    /// Combo box semantics with this expanded state, e.g. an editable dropdown.
    pub fn expanded(mut self, expanded: Option<bool>) -> Self {
        self.expanded = expanded;
        self
    }

    /// Active option of the field's popup list, for assistive tech.
    pub fn active_descendant(mut self, id: Option<Id>) -> Self {
        self.active_descendant = id;
        self
    }

    fn max_lines(&self) -> usize {
        self.rows.saturating_add(self.grow_rows)
    }

    fn multiline(&self) -> bool {
        self.max_lines() > 1
    }

    fn labeled(&self) -> bool {
        self.dress.label_visible && !self.label.is_empty()
    }

    fn has_toggle(&self) -> bool {
        self.masked && self.reveal_toggle && !self.multiline() && self.trailing.is_none()
    }

    fn has_trailing(&self) -> bool {
        self.has_toggle() || self.trailing.is_some() || self.dress.trailing_decoration.is_some()
    }

    fn is_invalid(&self) -> bool {
        self.dress.invalid || self.dress.error.is_some()
    }

    fn counter(&self, ui: &MineralUi<'_, K>, buffer: &EditBuffer<String>) -> Option<String> {
        let max = self.dress.max_chars?;
        Some(super::counter(ui.i18n(), self.shown(buffer).chars().count(), max))
    }

    fn support<'s>(&'s self, counter: Option<&'s str>) -> Option<TextSupport<'s>> {
        let error = self.dress.error.as_deref().filter(|e| !e.is_empty());
        let text = error.or(self.dress.supporting.as_deref());
        (text.is_some() || counter.is_some()).then_some(TextSupport {
            text,
            error: error.is_some(),
            counter,
            elide: self.dress.elide,
        })
    }

    fn shown<'s>(&'s self, buffer: &'s EditBuffer<String>) -> &'s str {
        if self.commit_on_submit {
            buffer.draft()
        } else {
            self.value
        }
    }

    fn look<'s>(&'s self, id: Id, lines: usize, width: f32, counter: Option<&'s str>) -> TextLook<'s, K> {
        TextLook {
            id,
            key: self.key.id(&self.salt),
            style: &self.style,
            label: if self.labeled() { &self.label } else { "" },
            required: self.dress.required,
            leading: self.dress.icon,
            trailing: self.has_trailing(),
            lines,
            multiline: self.multiline(),
            width,
            support: self.support(counter),
            invalid: self.is_invalid(),
            disabled: self.disabled,
        }
    }

    // Width the prefix and suffix take of a `span` wide editor area.
    fn affix_room(&self, ui: &MineralUi<'_, K>, m: &TextMetrics, span: f32) -> f32 {
        let room = |s: &Option<String>| {
            s.as_deref()
                .map_or(0.0, |s| line(ui, s, &m.format, span).size().x + m.affix_gap)
        };
        room(&self.dress.prefix) + room(&self.dress.suffix)
    }

    // Editor width of a `width` wide field.
    fn text_width(&self, ui: &MineralUi<'_, K>, m: &TextMetrics, width: f32) -> f32 {
        let span = width - m.text.left - m.text.right;
        span - self.affix_room(ui, m, span)
    }

    // Visible lines of a `width` wide field: `rows`, grown to the wrapped text up to `grow_rows` more.
    fn lines(&self, ui: &MineralUi<'_, K>, m: &TextMetrics, width: f32, buffer: &EditBuffer<String>) -> usize {
        if self.grow_rows == 0 {
            return self.rows;
        }
        let mut job = LayoutJob::single_section(self.shown(buffer).to_owned(), m.format.clone());
        job.wrap.max_width = self.text_width(ui, m, width).max(1.0);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        galley.rows.len().clamp(self.rows, self.max_lines())
    }

    fn base_id(&self, ui: &MineralUi<'_, K>) -> Id {
        ui.make_persistent_id(self.salt.id_salt())
    }
}

fn line(ui: &MineralUi<'_, impl Sized>, text: &str, format: &TextFormat, max_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), format.clone());
    job.wrap = TextWrapping::truncate_at_width(max_width.max(0.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

fn with_color(format: &TextFormat, color: Color32) -> TextFormat {
    TextFormat {
        color,
        ..format.clone()
    }
}

// Top of a `height` tall line in `rect` at `align`.
fn line_top(rect: Rect, height: f32, align: egui::Align) -> f32 {
    match align {
        egui::Align::Min => rect.top(),
        egui::Align::Center => rect.center().y - height / 2.0,
        egui::Align::Max => rect.bottom() - height,
    }
}

fn reveal_id(base: Id) -> Id {
    base.with("reveal")
}

fn trailing_id(base: Id) -> Id {
    base.with("trailing")
}

struct Editor<'p> {
    id: Id,
    rect: Rect,
    lines: usize,
    focused: bool,
    metrics: &'p TextMetrics,
    paint: &'p TextPaint,
}

impl<K: TextChrome> TextField<'_, K> {
    // Prefix, suffix and placeholder in the content rect; the editor rect they leave.
    fn paint_affixes(
        &self,
        ui: &mut MineralUi<'_, K>,
        content: Rect,
        m: &TextMetrics,
        paint: &TextPaint,
        empty: bool,
    ) -> Rect {
        let dir = ui.i18n().direction();
        let mut parts = Vec::new();
        let fade = |c: Color32, a: f32| c.gamma_multiply(a.clamp(0.0, 1.0));
        let affix = |s: &Option<String>| {
            s.as_deref()
                .map(|s| line(ui, s, &with_color(&m.format, Color32::PLACEHOLDER), content.width()))
        };
        let (prefix, suffix) = (affix(&self.dress.prefix), affix(&self.dress.suffix));
        let room = |g: &Option<Arc<Galley>>| g.as_ref().map_or(0.0, |g| g.size().x + m.affix_gap);
        let Sides { left, right } = dir.sides(room(&prefix), room(&suffix));
        let span = content.x_range();
        let text = Rect::from_min_max(
            pos2(content.left() + left, content.top()),
            pos2((content.right() - right).max(content.left() + left), content.bottom()),
        );
        let first = line(ui, " ", &m.format, f32::INFINITY).size().y;
        let top = line_top(text, first, if self.multiline() { egui::Align::Min } else { m.v_align });
        if paint.affix_alpha > 0.0 {
            if let Some(g) = prefix {
                let x = dir.span_x(span, Rangef::new(0.0, g.size().x));
                parts.push(TextPart::new(pos2(x, top), g, fade(paint.affix, paint.affix_alpha)));
            }
            if let Some(g) = suffix {
                let x = dir.reversed().span_x(span, Rangef::new(0.0, g.size().x));
                parts.push(TextPart::new(pos2(x, top), g, fade(paint.affix, paint.affix_alpha)));
            }
        }
        if let (Some(ph), true) = (&self.dress.placeholder, empty && paint.placeholder_alpha > 0.0) {
            let g = line(ui, ph, &with_color(&m.format, Color32::PLACEHOLDER), text.width());
            let x = dir.start_x(text, Rangef::new(0.0, g.size().x));
            parts.push(TextPart::new(
                pos2(x, top),
                g,
                fade(paint.placeholder, paint.placeholder_alpha),
            ));
        }
        if !parts.is_empty() {
            K::text_parts(ui, &parts);
        }
        text
    }

    fn show_editor(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        buffer: &mut EditBuffer<String>,
        session: &TextSession,
        cx: &Editor<'_>,
    ) -> Response {
        let mask = self.masked && !self.revealed;
        let rows = self.multiline().then_some(cx.lines);
        let (interactive, max_chars, event_filter) = (!self.disabled, self.dress.max_chars, self.event_filter);
        let format = with_color(&cx.metrics.format, cx.paint.input);
        let align = self.dress.text_align.unwrap_or(Edge::Start);
        let (tabular, elide) = (self.dress.tabular_figures, self.dress.elide);
        let text = session.text(self.value, buffer);
        // The unfocused editor stays for clicks and Tab; an elided or tabular copy is painted over its
        // transparent text.
        let part_format = with_color(&format, Color32::PLACEHOLDER);
        let display = (!cx.focused && rows.is_none() && !mask)
            .then(|| {
                if tabular {
                    let mut job = crate::kit::paint::tabular_figures(ui.ctx(), text, &part_format);
                    job.wrap = TextWrapping::truncate_at_width(cx.rect.width());
                    return Some(ui.fonts_mut(|f| f.layout_job(job)));
                }
                elide
                    .map(|e| crate::kit::paint::elided(ui.ctx(), text, &part_format, cx.rect.width(), e))
                    .filter(|g| g.elided || g.text() != text.as_str())
            })
            .flatten();
        let color = if display.is_some() {
            Color32::TRANSPARENT
        } else {
            cx.paint.input
        };
        if let Some(g) = &display {
            let x = ui
                .i18n()
                .direction()
                .measured_from(align)
                .start_x(cx.rect, Rangef::new(0.0, g.size().x));
            let y = line_top(cx.rect, g.size().y, cx.metrics.v_align);
            K::text_parts(ui, &[TextPart::new(pos2(x, y), Arc::clone(g), cx.paint.input)]);
        }
        BareEdit::new(cx.id, cx.rect, with_color(&format, color), cx.paint.selection)
            .caret(cx.paint.caret)
            .h_align(align)
            .v_align(if rows.is_some() {
                egui::Align::Min
            } else {
                cx.metrics.v_align
            })
            .mask(mask)
            .rows(rows)
            .stick_to_bottom(cx.focused)
            .session(session)
            .show(ui, text, |mut edit| {
                edit = edit.interactive(interactive);
                if let Some(n) = max_chars {
                    edit = edit.char_limit(n);
                }
                if let Some(f) = event_filter {
                    edit = edit.event_filter(f);
                }
                edit
            })
    }

    // Trailing slot; the reveal state after a toggle click.
    fn show_trailing(
        &self,
        ui: &mut MineralUi<'_, K>,
        base: Id,
        look: &TextLook<'_, K>,
        cx: (Rect, &TextMetrics, &TextPaint),
        out: &mut TextFieldOutput,
    ) -> bool {
        let (field, m, paint) = cx;
        let ctx = ui.ctx().clone();
        let x = ui
            .i18n()
            .direction()
            .reversed()
            .start_x(field, Rangef::point(m.trailing));
        let y = m.trailing_y.map_or(field.center().y, |y| field.top() + y);
        let center = pos2(x, y);
        let disabled = self.disabled;
        if let Some((icon, label)) = &self.trailing {
            let r = K::text_button(ui, center, trailing_id(base), *icon, look, paint);
            out.trailing_clicked = r.clicked();
            semantic::emit(&ctx, Some(r.id), r.rect, || {
                SemanticNode::new(look.key.sub("trailing"), Role::Button, label)
                    .clickable(Availability::disabled_if(disabled))
            });
        } else if self.has_toggle() {
            let icon = K::reveal_icon(ui, self.revealed);
            let r = K::text_button(ui, center, trailing_id(base), icon, look, paint);
            let revealed = self.revealed ^ r.clicked();
            if r.clicked() {
                revealed.store(&ctx, reveal_id(base));
                if ctx.current_pass_index() == 0 {
                    ctx.request_discard("password reveal toggled after the editor laid out");
                }
            }
            let name = ui.i18n().tr(if revealed {
                crate::i18n::msg::PASSWORD_HIDE
            } else {
                crate::i18n::msg::PASSWORD_SHOW
            });
            semantic::emit(&ctx, Some(r.id), r.rect, || {
                let mut n = SemanticNode::new(look.key.sub("reveal"), Role::Button, name)
                    .clickable(Availability::disabled_if(disabled));
                n.state.checked = Some(revealed.into());
                n
            });
            return revealed;
        } else if let Some(icon) = self.dress.trailing_decoration {
            K::text_icon(ui, center, icon, look, paint);
        }
        self.revealed
    }
}

impl<K: TextChrome> MineralWidget for TextField<'_, K> {
    type Kit = K;
    type State = EditBuffer<String>;
    type Output = TextFieldOutput;

    crate::kit::widget_meta!(salt, enabled, no_target, frame_sense);

    fn layout(&self, ui: &MineralUi<'_, K>, constraints: Constraints, buffer: &Self::State) -> Measure {
        let id = self.base_id(ui);
        let counter = self.counter(ui, buffer);
        let bound = constraints.max.x;
        let m = K::text_metrics(ui, &self.look(id, self.rows, bound, counter.as_deref()));
        let w = if m.fill_width && bound.is_finite() {
            bound
        } else {
            constraints.constrain(vec2(m.size.x, 0.0)).x
        };
        let lines = self.lines(ui, &m, w, buffer);
        #[expect(clippy::float_cmp, reason = "the width the metrics were measured at")]
        let m = if lines == self.rows && (w == bound || !m.fill_width) {
            m
        } else {
            K::text_metrics(ui, &self.look(id, lines, w, counter.as_deref()))
        };
        Measure::new(constraints.constrain(vec2(w, m.size.y))).margin(m.margin)
    }

    fn update(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        frame: &WidgetFrame<'_>,
        buffer: &mut EditBuffer<String>,
    ) -> WidgetResponse<TextFieldOutput> {
        let ctx = ui.ctx().clone();
        let base = self.base_id(ui);
        let edit_id = base.with("edit");
        let field = frame.zones.visual;
        let counter = self.counter(ui, buffer);
        let probe = K::text_metrics(ui, &self.look(base, self.rows, field.width(), counter.as_deref()));
        let lines = self.lines(ui, &probe, field.width(), buffer);
        let m = if lines == self.rows {
            probe
        } else {
            K::text_metrics(ui, &self.look(base, lines, field.width(), counter.as_deref()))
        };
        let mut out = TextFieldOutput::default();
        let focused = ctx.memory(|m| m.has_focus(edit_id));
        let session = TextSession::begin(&ctx, edit_id, self.commit_on_submit, !self.disabled, self.value, buffer);
        let empty = self.shown(buffer).is_empty();
        self.revealed = self.has_toggle() && bool::load(&ctx, reveal_id(base));
        let hovered = !self.disabled && ui.rect_contains_pointer(field);
        let live = TextLive {
            focused,
            filled: !empty,
            hovered,
            pressed: hovered && ctx.input(|i| i.pointer.primary_down()),
        };
        let paint = K::text_frame(
            ui,
            field,
            &self.look(base, lines, field.width(), counter.as_deref()),
            live,
        );
        let Sides { left, right } = ui.i18n().direction().sides(m.text.left, m.text.right);
        let content = Rect::from_min_max(
            pos2(field.left() + left, field.top() + m.text.top),
            pos2(
                (field.right() - right).max(field.left() + left),
                (field.bottom() - m.text.bottom).max(field.top() + m.text.top),
            ),
        );
        let text_rect = self.paint_affixes(ui, content, &m, &paint, empty);
        let mut te = self.show_editor(
            ui,
            buffer,
            &session,
            &Editor {
                id: edit_id,
                rect: text_rect,
                lines,
                focused,
                metrics: &m,
                paint: &paint,
            },
        );
        // After the editor: Tab order is registration order.
        self.revealed = self.show_trailing(
            ui,
            base,
            &self.look(base, lines, field.width(), counter.as_deref()),
            (field, &m, &paint),
            &mut out,
        );
        if !focused && !self.disabled && frame.response.clicked() {
            ctx.memory_mut(|m| m.request_focus(edit_id));
        }
        let settled = session.end(&mut te, self.multiline(), self.value, buffer);
        (out.edit, out.submitted, out.blurred, out.pending) =
            (settled.edit, settled.submitted, settled.blurred, settled.pending);
        let counter = self.counter(ui, buffer);
        let look = self.look(base, lines, field.width(), counter.as_deref());
        if look.support.is_some() {
            K::text_support(ui, field, &look, &paint);
        }
        if let Some(tip) = &self.dress.tooltip {
            K::text_tooltip(ui, &te, tip);
        }
        WidgetResponse::new(te, out).with_changed(settled.changed)
    }

    fn semantics(
        &self,
        _: &I18n,
        _: &WidgetResponse<TextFieldOutput>,
        buffer: &EditBuffer<String>,
    ) -> Option<SemanticNode> {
        let role = match self.spin {
            Some(_) => Role::SpinButton,
            None if self.expanded.is_some() => Role::ComboBox,
            _ if self.masked => Role::PasswordInput,
            _ if self.multiline() => Role::MultilineTextInput,
            _ => Role::TextInput,
        };
        let shown = self.shown(buffer);
        let value = if self.masked && !self.revealed {
            "*".repeat(shown.chars().count())
        } else {
            shown.to_owned()
        };
        let mut node = SemanticNode::new(self.key.id(&self.salt), role, &self.label)
            .value(value)
            .editable(Availability::disabled_if(self.disabled));
        node.state.invalid = self.is_invalid();
        node.state.required = self.dress.required;
        node.state.range = self.spin;
        node.state.expanded = self.expanded;
        node.active_descendant = self.active_descendant;
        if !self.disabled {
            node.actions.push(Action::ReplaceSelectedText);
            if self.spin.is_some() {
                node.actions.extend([Action::Increment, Action::Decrement]);
            }
            if self.expanded.is_some() {
                node.actions.push(Action::Expand);
            }
        }
        Some(node)
    }
}
