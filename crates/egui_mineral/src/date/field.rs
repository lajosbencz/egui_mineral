use std::sync::Arc;

use egui::{
    Color32, CursorIcon, Event, IMEPurpose, ImeEvent, Key, Rangef, Rect, Ui,
    accesskit::{Action as AkAction, ActionData},
    output::IMEOutput,
    pos2,
};

use super::{Date, DateBounds, DateSegments};
use crate::{
    edit::EditBuffer,
    i18n::{DateFields, DateLength, DatePart, Direction, DirectionExt as _, I18n, LocaleFormat, msg},
    kit,
    layout::{Constraints, Edge, Measure},
    semantic::{AgentKey, KeyedSalt, Role, SemanticNode},
    text::{Shell, TextChrome, TextDress, TextField, TextFieldOutput, TextLive, TextPart, line, line_top, with_color},
    widget::{Availability, MineralUi, MineralWidget, WidgetFrame, WidgetResponse},
};

/// Why typed date text binds no date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DateEntryError {
    /// Not a date in the locale's order.
    Invalid,
    /// Outside [`DateField::bounds`].
    OutOfRange,
}

impl DateEntryError {
    /// Localized message, e.g. for the field's support row.
    pub fn message(self, i18n: &I18n) -> String {
        i18n.tr(match self {
            Self::Invalid => msg::DATE_INVALID,
            Self::OutOfRange => msg::DATE_OUT_OF_RANGE,
        })
    }
}

/// Localized placeholder of an empty date segment, e.g. `yyyy`.
pub fn segment_hint(i18n: &I18n, part: DatePart) -> String {
    i18n.tr(match part {
        DatePart::Year => msg::DATE_HINT_YEAR,
        DatePart::Month => msg::DATE_HINT_MONTH,
        DatePart::Day => msg::DATE_HINT_DAY,
    })
}

#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DateFieldState {
    segments: Option<DateSegments>,
    active: usize,
    last: Option<Date>,
}

/// Locale-ordered segmented date entry over the kit's [`TextField`] chrome ([`TextChrome`]): day, month and year
/// segments typed or stepped with the arrow keys. An invalid or out-of-range entry shows its own error before
/// [`Self::error`]; the support row is always reserved, so it appears without a layout shift.
#[derive(Debug)]
#[must_use = "show with ui.mineral(..)"]
pub struct DateField<'a, K: TextChrome> {
    salt: KeyedSalt,
    key: AgentKey,
    label: String,
    value: &'a mut Option<Date>,
    bounds: DateBounds,
    disabled: bool,
    style: K::TextStyle,
    dress: TextDress,
}

impl<'a, K: TextChrome> DateField<'a, K> {
    /// `label` is the field label; `value` is the bound date, `None` while empty or invalid. Agent key
    /// `<id_salt>-date`.
    pub fn new(id_salt: impl Into<KeyedSalt>, label: impl Into<String>, value: &'a mut Option<Date>) -> Self {
        Self {
            salt: id_salt.into(),
            key: crate::agent_key!("date"),
            label: label.into(),
            value,
            bounds: DateBounds::default(),
            disabled: false,
            style: K::TextStyle::default(),
            dress: TextDress::default(),
        }
    }

    crate::text::dress_setters!();

    /// Reading-order edge the segments align to; default [`Edge::Start`].
    pub fn text_align(mut self, text_align: Edge) -> Self {
        self.dress.text_align = Some(text_align);
        self
    }

    /// Allowed range; out-of-range entries show an error. Default unbounded.
    pub fn bounds(mut self, bounds: DateBounds) -> Self {
        self.bounds = bounds;
        self
    }

    /// Greys out the field; the text is read-only.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Replaces the `<id_salt>-date` agent key.
    pub fn agent_key(mut self, key: impl Into<crate::semantic::StableId>) -> Self {
        self.key = AgentKey::Custom(key.into());
        self
    }

    // The text field whose chrome this one borrows; the segments replace its editor and placeholder.
    fn field<'t>(&self, scratch: &'t mut String, error: Option<String>) -> TextField<'t, K> {
        let mut dress = self.dress.clone();
        (dress.placeholder, dress.max_chars, dress.elide) = (None, None, None);
        if error.is_some() {
            dress.error = error;
        }
        TextField::new(self.salt.clone(), self.label.clone(), scratch)
            .style(self.style.clone())
            .dress(dress)
            .disabled(self.disabled)
            .support_row(true)
            .agent_key_from(self.key.clone())
    }

    fn entry_error(&self, i18n: &I18n, seg: &DateSegments) -> Option<String> {
        let parsed = seg.date();
        let complete = (0..3).all(|i| seg.value(i).is_some());
        let error = if parsed.is_some_and(|d| !self.bounds.contains(d)) {
            Some(DateEntryError::OutOfRange)
        } else if !seg.is_empty() && complete && parsed.is_none() {
            Some(DateEntryError::Invalid)
        } else {
            None
        };
        error.map(|e| e.message(i18n))
    }
}

impl<K: TextChrome> MineralWidget for DateField<'_, K> {
    type Kit = K;
    type State = DateFieldState;
    type Output = TextFieldOutput;

    crate::kit::widget_meta!(salt, enabled, no_target);

    fn layout(&self, ui: &MineralUi<'_, K>, c: Constraints, _: &DateFieldState) -> Measure {
        let mut scratch = String::new();
        self.field(&mut scratch, None).layout(ui, c, &EditBuffer::default())
    }

    fn update(
        &mut self,
        ui: &mut MineralUi<'_, K>,
        frame: &WidgetFrame<'_>,
        st: &mut DateFieldState,
    ) -> WidgetResponse<TextFieldOutput> {
        let ctx = ui.ctx().clone();
        let i18n = ui.i18n();
        let fmt = i18n.format();
        let order = fmt.date_order();
        let r = frame.response.clone();
        let field = frame.zones.visual;
        let dir = i18n.direction();
        let before = *self.value;

        let mut seg = match st.segments {
            Some(s) if s.order() == order && st.last == *self.value => s,
            _ => {
                st.active = 0;
                DateSegments::from_date(order, *self.value)
            }
        };
        let mut edited = false;
        let focused = r.has_focus();
        let submitted = focused && !self.disabled && ctx.input(|i| i.key_pressed(Key::Enter));
        if submitted {
            seg.commit();
        }
        if focused && !self.disabled {
            kit::interact::lock_arrows(&ctx, r.id, kit::interact::Arrows::Both);
            let events = ctx.input(|i| i.events.clone());
            edited |= apply_events(events, &mut seg, &mut st.active, fmt.as_ref(), dir);
        }
        if !focused {
            seg.commit();
        }
        // AccessKit/agent SetValue with a typed date.
        if let Some(s) = typed_value(&ctx, r.id).filter(|_| !self.disabled) {
            let date = fmt.parse_date(&s);
            if date.is_some() || s.trim().is_empty() {
                seg = DateSegments::from_date(order, date);
                edited = true;
            } else {
                kit::sanitize::report(format_args!(
                    "SetValue on {:?}: not a date ({} chars)",
                    r.id,
                    s.chars().count()
                ));
            }
        }
        if edited {
            *self.value = seg.date().filter(|d| self.bounds.contains(*d));
        }

        let mut scratch = String::new();
        let tf = self.field(&mut scratch, self.entry_error(i18n, &seg));
        let hovered = !self.disabled && ui.rect_contains_pointer(field);
        let live = TextLive {
            focused,
            filled: !seg.is_empty(),
            hovered,
            pressed: hovered && ctx.input(|i| i.pointer.primary_down()),
        };
        let shell = tf.shell(ui, field, live);
        let align = self.dress.text_align.unwrap_or(Edge::Start);
        let seg_rects = paint_segments(ui, &shell, &seg, (focused.then_some(st.active), align), fmt.as_ref());
        if r.hovered() && !self.disabled {
            ctx.set_cursor_icon(CursorIcon::Text);
        }
        if let Some(pt) = frame.press_pos().filter(|_| !self.disabled) {
            r.request_focus();
            seg.commit();
            st.active = nearest_segment(&seg_rects, pt);
        }
        if focused && !self.disabled && ctx.memory(|m| m.owns_ime_events(r.id)) {
            let at = seg_rects.get(st.active).copied().unwrap_or(Rect::NOTHING);
            request_ime(ui, field, at);
        }
        tf.finish(ui, field, &shell.paint, &r);

        st.segments = Some(seg);
        st.last = *self.value;
        let mut out = TextFieldOutput::default();
        (out.submitted, out.blurred) = (submitted, r.lost_focus());
        WidgetResponse::new(r, out).with_changed(*self.value != before)
    }

    fn semantics(&self, i18n: &I18n, _: &WidgetResponse<TextFieldOutput>, st: &DateFieldState) -> Option<SemanticNode> {
        let value = self.value.map_or_else(String::new, |d| {
            i18n.format().date(d, DateFields::YearMonthDay, DateLength::Numeric)
        });
        let mut n = SemanticNode::new(self.key.id(&self.salt), Role::DateInput, &self.label).value(value);
        n.state.invalid = self.dress.invalid
            || self.dress.error.is_some()
            || st.segments.is_some_and(|s| !s.is_empty() && self.value.is_none());
        n.state.required = self.dress.required;
        Some(n.editable(Availability::disabled_if(self.disabled)))
    }
}

fn separator(fmt: &dyn LocaleFormat) -> String {
    let s = fmt.ascii_digits(&fmt.date(
        Date::constant(2001, 11, 22),
        DateFields::YearMonthDay,
        DateLength::Numeric,
    ));
    let rest = s.trim_start_matches(|c: char| !c.is_ascii_digit());
    let tail = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let sep: String = tail.chars().take_while(|c| !c.is_ascii_digit()).collect();
    if sep.is_empty() {
        kit::sanitize::report(format_args!("LocaleFormat numeric date has no field separator"));
        return "/".into();
    }
    sep
}

fn apply_events(
    events: Vec<Event>,
    seg: &mut DateSegments,
    active: &mut usize,
    fmt: &dyn LocaleFormat,
    dir: Direction,
) -> bool {
    let next = |a: usize| a.saturating_add(1).min(2);
    let mut edited = false;
    for e in events {
        match e {
            // Soft keyboards deliver text as IME commits and deletions as surrounding deletes.
            Event::Ime(ImeEvent::DeleteSurrounding { before_chars, .. }) => {
                for _ in 0..before_chars {
                    *active = seg.clear(*active);
                }
                edited |= before_chars > 0;
            }
            Event::Text(s) | Event::Ime(ImeEvent::Commit(s)) => {
                for ch in fmt.ascii_digits(&s).chars() {
                    if let Some(d) = ch.to_digit(10).and_then(|d| u8::try_from(d).ok()) {
                        *active = seg.digit(*active, d);
                    } else if !ch.is_whitespace() {
                        seg.commit();
                        *active = next(*active);
                    }
                    edited = true;
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.any() => {
                edited = true;
                match key {
                    Key::Backspace | Key::Delete => *active = seg.clear(*active),
                    Key::ArrowUp => seg.bump(*active, 1, super::today()),
                    Key::ArrowDown => seg.bump(*active, -1, super::today()),
                    Key::ArrowLeft | Key::ArrowRight => {
                        seg.commit();
                        *active = if key == dir.forward_key() {
                            next(*active)
                        } else {
                            active.saturating_sub(1)
                        };
                    }
                    Key::Home => *active = 0,
                    Key::End => *active = 2,
                    _ => edited = false,
                }
            }
            _ => {}
        }
    }
    edited
}

fn nearest_segment(rects: &[Rect; 3], pt: egui::Pos2) -> usize {
    let d = |r: &Rect| (r.center().x - pt.x).abs();
    rects
        .iter()
        .enumerate()
        .filter(|(_, r)| r.is_positive())
        .min_by(|(_, a), (_, b)| d(a).total_cmp(&d(b)))
        .map_or(0, |(i, _)| i)
}

fn typed_value(ctx: &egui::Context, id: egui::Id) -> Option<String> {
    ctx.input(|i| {
        i.accesskit_action_requests(id, AkAction::SetValue)
            .find_map(|a| match &a.data {
                Some(ActionData::Value(s)) => Some(s.to_string()),
                _ => None,
            })
    })
}

// Segments and separators in reading order in the shell's text rect; the segment rects for pointer hits.
fn paint_segments<K: TextChrome>(
    ui: &mut MineralUi<'_, K>,
    shell: &Shell,
    seg: &DateSegments,
    (active, align): (Option<usize>, Edge),
    fmt: &dyn LocaleFormat,
) -> [Rect; 3] {
    let mut rects = [Rect::NOTHING; 3];
    let (m, paint, text) = (&shell.metrics, &shell.paint, shell.text);
    // Empty, the hints fade with the placeholder (a resting floating label covers them).
    let alpha = if seg.is_empty() { paint.placeholder_alpha } else { 1.0 };
    if alpha <= 0.0 {
        return rects;
    }
    let i18n = ui.i18n();
    let dir = i18n.direction();
    let format = with_color(&m.format, Color32::PLACEHOLDER);
    let sep = line(ui, &separator(fmt), &format, text.width());
    // Galley, color, fill and segment index of each run in reading order.
    let mut runs = Vec::new();
    for (i, f) in fmt.date_order().iter().enumerate() {
        if i > 0 {
            runs.push((Arc::clone(&sep), paint.input, None, None));
        }
        // Digits keep one width; the active segment shows as selected text.
        let fill = (active == Some(i)).then_some(paint.selection);
        let run = match seg.text(i) {
            Some(s) => {
                let job = crate::kit::paint::tabular_figures(ui.ctx(), &fmt.native_digits(&s), &format);
                (ui.fonts_mut(|f| f.layout_job(job)), paint.input, fill, Some(i))
            }
            None => (
                line(ui, &segment_hint(i18n, *f), &format, text.width()),
                paint.placeholder,
                fill,
                Some(i),
            ),
        };
        runs.push(run);
    }
    let total: f32 = runs.iter().map(|r| r.0.size().x).sum();
    let mut offset = match align {
        Edge::Start => 0.0,
        Edge::End => (text.width() - total).max(0.0),
    };
    let mut parts = Vec::new();
    for (g, color, fill, index) in runs {
        let size = g.size();
        let x = dir.span_x(text.x_range(), Rangef::new(offset, offset + size.x));
        let rect = Rect::from_min_size(pos2(x, line_top(text, size.y, m.v_align)), size);
        let mut part = TextPart::new(rect.min, g, color.gamma_multiply(alpha));
        part.fill = fill;
        parts.push(part);
        offset += size.x;
        if let Some(r) = index.and_then(|i| rects.get_mut(i)) {
            *r = rect;
        }
    }
    K::text_parts(ui, &parts);
    rects
}

// winit set_ime_allowed, eframe web text agent
#[expect(clippy::arithmetic_side_effects, reason = "float transform of screen rects")]
fn request_ime(ui: &Ui, field: Rect, segment: Rect) {
    let ctx = ui.ctx();
    let to_global = ctx.layer_transform_to_global(ui.layer_id()).unwrap_or_default();
    let at = if segment.is_positive() { segment } else { field };
    ctx.output_mut(|o| {
        o.ime = Some(IMEOutput {
            purpose: IMEPurpose::Normal,
            rect: to_global * field,
            cursor_rect: to_global * Rect::from_x_y_ranges(at.left()..=at.left() + 1.0, at.y_range()),
            should_interrupt_composition: false,
        });
    });
}
