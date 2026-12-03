use std::sync::Arc;

use egui::{
    Align, Color32, Galley, Id, Pos2, Rangef, Rect, Response, Sense, UiBuilder, epaint::MarginF32, pos2,
    text::LayoutJob, vec2,
};
use egui_mineral::i18n::DirectionExt as _;
use egui_mineral::{
    i18n::Direction,
    icon::Icon,
    layout::Elide,
    semantic::{self, Role, SemanticNode},
    text::{TextChrome, TextLive, TextLook, TextMetrics, TextPaint, TextPart, TextPurpose, TextSupport},
    widget::MineralUi,
};

use super::field::Validation;
use super::label::FieldLabel;
use super::textbox::{Chrome, InputAppearance, Live, Slots, pads, paint_frame};
use crate::spec::ColorToken::{
    ColorCompoundBrandStroke, ColorNeutralForeground3, ColorPaletteRedForeground1, ColorSubtleBackgroundHover,
};
use crate::{
    Fluent, FluentExt as _, Size,
    spec::{
        defaults::{field as fd, input as inp, search_box as sb, spin_button as sp, textarea as ta},
        tokens::{geometry as g, typography as ty},
    },
    widget::paint,
};

/// Fluent `Input`, or `Textarea` past one row, with the `Field` label above it and its hint or validation
/// message below.
pub type TextField<'a> = egui_mineral::text::TextField<'a, Fluent>;

/// Fluent look of a [`TextField`], set with [`TextFieldExt`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TextFieldStyle {
    /// `appearance`.
    pub appearance: InputAppearance,
    /// `size`.
    pub size: Size,
}

/// Fluent setters of [`TextField`].
pub trait TextFieldExt: Sized {
    /// Default [`InputAppearance::Outline`].
    #[must_use]
    fn appearance(self, appearance: InputAppearance) -> Self;

    /// Default [`Size::Medium`].
    #[must_use]
    fn size(self, size: Size) -> Self;

    /// Validation state, as [`FieldContext::validation`](super::FieldContext::validation) hands it over: only
    /// [`Validation::Error`] marks the field invalid, the `Field` shows every message.
    #[must_use]
    fn validation(self, validation: Option<Validation>) -> Self;
}

// `TextFieldExt` for a core field aliased with the `Fluent` kit.
macro_rules! text_field_ext {
    ($ty:ty $(, $g:ident: $b:path)?) => {
        impl$(<$g: $b>)? $crate::inputs::TextFieldExt for $ty {
            fn appearance(mut self, appearance: $crate::inputs::InputAppearance) -> Self {
                self.style_mut().appearance = appearance;
                self
            }

            fn size(mut self, size: $crate::Size) -> Self {
                self.style_mut().size = size;
                self
            }

            fn validation(self, validation: Option<$crate::inputs::Validation>) -> Self {
                self.invalid(validation == Some($crate::inputs::Validation::Error))
            }
        }
    };
}
pub(crate) use text_field_ext;

text_field_ext!(TextField<'_>);

fn chrome(look: &TextLook<'_, Fluent>) -> Chrome {
    Chrome {
        appearance: look.style.appearance,
        size: if look.purpose == TextPurpose::Steps {
            spin_size(look.style.size)
        } else {
            look.style.size
        },
        invalid: look.invalid,
        disabled: look.disabled,
    }
}

// Metrics of `look`; a search box has its own paddings (react-search useSearchBoxStyles.styles.ts useRootStyles,
// useInputStyles) and no gap after its icon.
fn metrics(look: &TextLook<'_, Fluent>) -> super::textbox::Metrics {
    let mut m = chrome(look).metrics();
    if look.purpose == TextPurpose::Search {
        m.root = match look.style.size {
            Size::Small => g::SPACING_HORIZONTAL_S_NUDGE,
            Size::Medium => g::SPACING_HORIZONTAL_S,
            Size::Large => g::SPACING_HORIZONTAL_M_NUDGE,
        };
        m.input = g::SPACING_HORIZONTAL_S_NUDGE;
        m.gap = 0.0;
    }
    m
}

// Trailing button icon: a search box's dismiss icon (useDismissStyles), else the content icon.
fn button_icon(look: &TextLook<'_, Fluent>) -> f32 {
    if look.purpose == TextPurpose::Search {
        match look.style.size {
            Size::Small => sb::DISMISS_ICON_SMALL,
            Size::Medium => sb::DISMISS_ICON,
            Size::Large => sb::DISMISS_ICON_LARGE,
        }
    } else {
        metrics(look).icon
    }
}

// react-spinbutton has no large size: large is medium.
pub(super) const fn spin_size(size: Size) -> Size {
    match size {
        Size::Small => Size::Small,
        Size::Medium | Size::Large => Size::Medium,
    }
}

// react-spinbutton useSpinButtonStyles.styles.ts: root padding start, the 24 wide button column at the end and
// `spacingHorizontalXS` before it.
fn spin_insets(out: &mut TextMetrics, look: &TextLook<'_, Fluent>, m: &super::textbox::Metrics) {
    let stroke = g::STROKE_WIDTH_THIN;
    let pad = match look.style.size {
        Size::Small => g::SPACING_HORIZONTAL_S,
        Size::Medium | Size::Large => g::SPACING_HORIZONTAL_M_NUDGE,
    };
    if look.leading.is_none() {
        out.text.left = stroke + pad;
    }
    let column = sp::BUTTON_WIDTH + g::SPACING_HORIZONTAL_XS;
    out.text.right = column + if look.trailing { m.icon + m.gap } else { 0.0 };
    out.trailing = column + m.icon / 2.0;
}

// react-textarea useTextareaStyles.styles.ts small, medium, large: min and max height, padding (v, h).
fn area_spec(size: Size) -> (f32, f32, f32, f32) {
    match size {
        Size::Small => (
            ta::MIN_HEIGHT_SMALL,
            ta::MAX_HEIGHT_SMALL,
            g::SPACING_VERTICAL_XS,
            g::SPACING_HORIZONTAL_S_NUDGE + g::SPACING_HORIZONTAL_XXS,
        ),
        Size::Medium => (
            ta::MIN_HEIGHT_MEDIUM,
            ta::MAX_HEIGHT_MEDIUM,
            g::SPACING_VERTICAL_S_NUDGE,
            g::SPACING_HORIZONTAL_M_NUDGE + g::SPACING_HORIZONTAL_XXS,
        ),
        Size::Large => (
            ta::MIN_HEIGHT_LARGE,
            ta::MAX_HEIGHT_LARGE,
            g::SPACING_VERTICAL_S,
            g::SPACING_HORIZONTAL_M + g::SPACING_HORIZONTAL_XXS,
        ),
    }
}

// react-field useLabelStyles vertical, verticalLarge: space above the label and between it and the control.
fn label_pads(size: Size) -> (f32, f32) {
    match size {
        Size::Large => (
            fd::LABEL_PADDING_VERTICAL_LARGE,
            fd::LABEL_PADDING_VERTICAL_LARGE + g::SPACING_VERTICAL_XS,
        ),
        _ => (g::SPACING_VERTICAL_XXS, 2.0 * g::SPACING_VERTICAL_XXS),
    }
}

fn field_label(look: &TextLook<'_, Fluent>) -> FieldLabel {
    FieldLabel::new("label", look.label)
        .size(look.style.size)
        .required(look.required)
        .disabled(look.disabled)
}

// Narrower wrap room breaks the message into a few glyphs per line; it elides instead.
const MIN_WRAP_ROOM: f32 = 48.0;

// Support row galleys at `width`: the message, the counter and the message's start indent.
struct SupportRow {
    text: Option<Arc<Galley>>,
    count: Option<Arc<Galley>>,
    indent: f32,
}

impl SupportRow {
    fn new(ctx: &egui::Context, width: f32, support: &TextSupport<'_>, rtl: bool) -> Self {
        let format = crate::typography::format(
            ctx,
            crate::typography::TypeSpec {
                size: ty::FONT_SIZE_BASE_200,
                line_height: ty::LINE_HEIGHT_BASE_200,
                weight: ty::FONT_WEIGHT_REGULAR,
            },
            Color32::PLACEHOLDER,
        );
        let layout = |job: LayoutJob| ctx.fonts_mut(|f| f.layout_job(job));
        let count = support
            .counter
            .map(|c| layout(LayoutJob::single_section(c.to_owned(), format.clone())));
        let count_w = count.as_ref().map_or(0.0, |g| g.size().x + g::SPACING_HORIZONTAL_S);
        // `useSecondaryTextBaseClassName`: the error icon hangs in the start padding.
        let indent = if support.error {
            fd::VALIDATION_ICON + g::SPACING_HORIZONTAL_XS
        } else {
            0.0
        };
        let room = (width - indent - count_w).max(0.0);
        let elide = support.elide.or((room < MIN_WRAP_ROOM).then_some(Elide::End));
        let text = support.text.map(|text| {
            elide.map_or_else(
                || {
                    let mut job = LayoutJob::single_section(text.to_owned(), format.clone());
                    job.wrap.max_width = room;
                    job.halign = if rtl { Align::RIGHT } else { Align::LEFT };
                    layout(job)
                },
                |elide| egui_mineral::kit::paint::elided(ctx, text, &format, room, elide),
            )
        });
        Self { text, count, indent }
    }

    fn height(&self) -> f32 {
        self.text
            .as_ref()
            .map_or(0.0, |g| g.size().y)
            .max(ty::LINE_HEIGHT_BASE_200)
    }
}

// Start padding and first line center of a multiline field.
fn area_slot(look: &TextLook<'_, Fluent>, line: f32) -> (f32, f32) {
    let (_, _, pad_v, pad_h) = area_spec(look.style.size);
    let stroke = g::STROKE_WIDTH_THIN;
    (stroke + pad_h, stroke + pad_v + line / 2.0)
}

impl TextChrome for Fluent {
    type TextStyle = TextFieldStyle;

    fn text_metrics(ui: &MineralUi<'_, Self>, look: &TextLook<'_, Self>) -> TextMetrics {
        let c = chrome(look);
        let m = metrics(look);
        let format = c.text_format(ui.ctx(), &ui.tokens());
        let stroke = g::STROKE_WIDTH_THIN;
        let mut out = if look.multiline {
            let (min, max, pad_v, pad_h) = area_spec(look.style.size);
            // Border box: the text, `padding-bottom` for the focus underline and both borders.
            let text = look.lines as f32 * m.line + 2.0 * pad_v;
            let height = text.clamp(min, max) + ta::FOCUS_UNDERLINE + 2.0 * stroke;
            let mut out = TextMetrics::new(vec2(inp::DEFAULT_WIDTH, height), format);
            let slot = |taken: bool| if taken { m.icon + m.gap } else { 0.0 };
            out.text = MarginF32 {
                left: stroke + pad_h + slot(look.leading.is_some()),
                right: stroke + pad_h + slot(look.trailing),
                top: stroke + pad_v,
                bottom: stroke + pad_v + ta::FOCUS_UNDERLINE,
            };
            let (start, center) = area_slot(look, m.line);
            out.trailing = start + m.icon / 2.0;
            out.trailing_y = Some(center);
            out
        } else {
            let p = pads(
                &m,
                Slots {
                    before: look.leading.is_some(),
                    after: look.trailing,
                },
            );
            let mut out = TextMetrics::new(vec2(inp::DEFAULT_WIDTH, m.height), format);
            out.text = MarginF32 {
                left: stroke + p.start,
                right: stroke + p.end,
                top: stroke,
                bottom: stroke,
            };
            out.v_align = egui::Align::Center;
            out.trailing = stroke + m.root + m.icon / 2.0;
            if look.purpose == TextPurpose::Steps {
                spin_insets(&mut out, look, &m);
            }
            if look.purpose == TextPurpose::Search {
                let icon = button_icon(look);
                let dismiss = if look.trailing {
                    g::SPACING_HORIZONTAL_M + icon
                } else {
                    0.0
                };
                out.text.right = stroke + m.root + dismiss;
                out.trailing = stroke + m.root + icon / 2.0;
            }
            out
        };
        out.fill_width = true;
        out.affix_gap = m.gap;
        if !look.label.is_empty() {
            out.margin.top = field_label_top(ui, look);
        }
        if let Some(support) = &look.support {
            out.margin.bottom = g::SPACING_VERTICAL_XXS
                + SupportRow::new(ui.ctx(), look.width, support, ui.i18n().direction() == Direction::Rtl).height();
        }
        out
    }

    fn text_frame(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, live: TextLive) -> TextPaint {
        let t = ui.tokens();
        let c = chrome(look);
        let m = metrics(look);
        paint_frame(
            ui,
            look.id,
            field,
            c,
            Live {
                hovered: live.hovered,
                pressed: live.pressed,
                focused: live.focused,
            },
            &t,
        );
        let dir = ui.i18n().direction();
        if let Some(icon) = look.leading {
            let (start, y) = if look.multiline {
                let (start, center) = area_slot(look, m.line);
                (start, field.top() + center)
            } else {
                (g::STROKE_WIDTH_THIN + m.root, field.center().y)
            };
            let x = dir.start_x(field, Rangef::new(start, start + m.icon)) + m.icon / 2.0;
            paint::icon(ui.painter(), pos2(x, y), icon, false, m.icon, c.icon_color(&t));
        }
        if !look.label.is_empty() {
            let (above, _) = label_pads(look.style.size);
            let label = field_label(look);
            let size = label.size_wrapped(ui, look.width);
            let top = field.top() - field_label_top(ui, look) + above;
            let rect = Rect::from_min_size(pos2(field.left(), top), vec2(field.width(), size.y));
            let rt = ui.rt();
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(dir.column()));
            let r = label.paint(&mut rt.ui(&mut child));
            let name = look.label.to_owned();
            semantic::emit(ui.ctx(), None, r.rect, || {
                SemanticNode::new(look.key.sub("label"), Role::Label, name)
            });
        }
        let format = c.text_format(ui.ctx(), &t);
        let mut p = TextPaint::new(format.color, t.color(ColorCompoundBrandStroke).gamma_multiply(0.4));
        p.placeholder = c.placeholder_color(&t);
        p.affix = c.icon_color(&t);
        p.trailing = c.icon_color(&t);
        p.support = t.color(ColorNeutralForeground3);
        p
    }

    fn text_button(
        ui: &mut MineralUi<'_, Self>,
        center: Pos2,
        id: Id,
        icon: Icon,
        look: &TextLook<'_, Self>,
        paint: &TextPaint,
    ) -> Response {
        let t = ui.tokens();
        let size = button_icon(look);
        let slot = Rect::from_center_size(center, vec2(size, size));
        let sense = if look.disabled { Sense::hover() } else { Sense::click() };
        let r = ui.interact(slot.expand(g::SPACING_HORIZONTAL_XS), id, sense);
        if r.hovered() && look.purpose != TextPurpose::Search {
            ui.painter()
                .rect_filled(r.rect, g::BORDER_RADIUS_MEDIUM, t.color(ColorSubtleBackgroundHover));
        }
        paint::icon(ui.painter(), center, icon, r.hovered(), size, paint.trailing);
        r
    }

    fn text_icon(ui: &mut MineralUi<'_, Self>, center: Pos2, icon: Icon, look: &TextLook<'_, Self>, paint: &TextPaint) {
        let size = metrics(look).icon;
        paint::icon(ui.painter(), center, icon, false, size, paint.trailing);
    }

    fn reveal_icon(ui: &MineralUi<'_, Self>, revealed: bool) -> Icon {
        if revealed { ui.icons().eye_off } else { ui.icons().eye }
    }

    fn text_parts(ui: &mut MineralUi<'_, Self>, parts: &[TextPart]) {
        for part in parts {
            if let Some(fill) = part.fill {
                ui.painter()
                    .rect_filled(Rect::from_min_size(part.pos, part.galley.size()), 0, fill);
            }
            ui.painter().galley(part.pos, Arc::clone(&part.galley), part.color);
        }
    }

    fn text_support(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, paint: &TextPaint) {
        let Some(support) = look.support else { return };
        let t = ui.tokens();
        let dir = ui.i18n().direction();
        let row = SupportRow::new(ui.ctx(), field.width(), &support, dir == Direction::Rtl);
        let y = field.bottom() + g::SPACING_VERTICAL_XXS;
        let p = ui.painter().clone();
        if let (Some(g), Some(text)) = (row.text, support.text) {
            let color = if support.error {
                t.color(ColorPaletteRedForeground1)
            } else {
                paint.support
            };
            let x = dir.start_x(field, Rangef::new(row.indent, row.indent + g.size().x));
            let rect = Rect::from_min_size(pos2(x, y), g.size());
            // A right-aligned galley's rows end at its position.
            let at = if g.job.halign == Align::RIGHT {
                rect.right_top()
            } else {
                rect.min
            };
            p.galley(at, g, color);
            let part = if support.error { "validation-message" } else { "hint" };
            semantic::emit(ui.ctx(), None, rect, || {
                SemanticNode::new(look.key.sub(part), Role::Label, text)
            });
            if support.error {
                let at = dir.start_x(field, Rangef::new(0.0, fd::VALIDATION_ICON));
                let center = pos2(at + fd::VALIDATION_ICON / 2.0, y + ty::LINE_HEIGHT_BASE_200 / 2.0);
                let icon = ui.icons().error_circle;
                paint::icon(&p, center, icon, true, fd::VALIDATION_ICON, color);
            }
        }
        if let Some(g) = row.count {
            let x = dir.reversed().start_x(field, Rangef::new(0.0, g.size().x));
            p.galley(pos2(x, y), g, paint.support);
        }
    }
}

// Height of the label block above the container.
fn field_label_top(ui: &MineralUi<'_, Fluent>, look: &TextLook<'_, Fluent>) -> f32 {
    let (above, below) = label_pads(look.style.size);
    above + field_label(look).size_wrapped(ui, look.width).y + below
}
