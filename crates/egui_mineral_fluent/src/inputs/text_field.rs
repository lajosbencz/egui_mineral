use egui::{
    Color32, Id, Pos2, Rangef, Rect, Response, Sense, UiBuilder, epaint::MarginF32, pos2, text::LayoutJob, vec2,
};
use egui_mineral::i18n::DirectionExt as _;
use egui_mineral::{
    icon::Icon,
    semantic::{self, Role, SemanticNode},
    text::{TextChrome, TextLive, TextLook, TextMetrics, TextPaint, TextPart, TextSupport},
    widget::MineralUi,
};

use super::label::FieldLabel;
use super::textbox::{Chrome, InputAppearance, Live, Slots, pads, paint_frame};
use crate::spec::ColorToken::{
    ColorCompoundBrandStroke, ColorNeutralForeground3, ColorPaletteRedForeground1, ColorSubtleBackgroundHover,
};
use crate::{
    Fluent, FluentExt as _, Size,
    spec::{
        defaults::{field as fd, input as inp, textarea as ta},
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
}

impl TextFieldExt for TextField<'_> {
    fn appearance(mut self, appearance: InputAppearance) -> Self {
        self.style_mut().appearance = appearance;
        self
    }

    fn size(mut self, size: Size) -> Self {
        self.style_mut().size = size;
        self
    }
}

fn chrome(look: &TextLook<'_, Fluent>) -> Chrome {
    Chrome {
        appearance: look.style.appearance,
        size: look.style.size,
        invalid: look.invalid,
        disabled: look.disabled,
    }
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

impl TextChrome for Fluent {
    type TextStyle = TextFieldStyle;

    fn text_metrics(ui: &MineralUi<'_, Self>, look: &TextLook<'_, Self>) -> TextMetrics {
        let c = chrome(look);
        let m = c.metrics();
        let format = c.text_format(ui.ctx(), &ui.tokens());
        let stroke = g::STROKE_WIDTH_THIN;
        let mut out = if look.lines > 1 {
            let (min, max, pad_v, pad_h) = area_spec(look.style.size);
            // Border box: the text, `padding-bottom` for the focus underline and both borders.
            let text = look.lines as f32 * m.line + 2.0 * pad_v;
            let height = text.clamp(min, max) + ta::FOCUS_UNDERLINE + 2.0 * stroke;
            let mut out = TextMetrics::new(vec2(inp::DEFAULT_WIDTH, height), format);
            out.text = MarginF32 {
                left: stroke + pad_h,
                right: stroke + pad_h,
                top: stroke + pad_v,
                bottom: stroke + pad_v + ta::FOCUS_UNDERLINE,
            };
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
            out
        };
        out.fill_width = true;
        out.affix_gap = m.gap;
        out.trailing = stroke + m.root + m.icon / 2.0;
        if !look.label.is_empty() {
            out.margin.top = field_label_top(ui, look);
        }
        if look.support {
            out.margin.bottom = g::SPACING_VERTICAL_XXS + ty::LINE_HEIGHT_BASE_200;
        }
        out
    }

    fn text_frame(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, live: TextLive) -> TextPaint {
        let t = ui.tokens();
        let c = chrome(look);
        let m = c.metrics();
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
        if let (Some(icon), true) = (look.leading, look.lines <= 1) {
            let start = g::STROKE_WIDTH_THIN + m.root;
            let x = dir.start_x(field, Rangef::new(start, start + m.icon)) + m.icon / 2.0;
            paint::icon(
                ui.painter(),
                pos2(x, field.center().y),
                icon,
                false,
                m.icon,
                c.icon_color(&t),
            );
        }
        if !look.label.is_empty() {
            let (above, _) = label_pads(look.style.size);
            let label = field_label(look);
            let size = label.size_wrapped(ui, field.width());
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
        paint: &TextPaint,
        disabled: bool,
    ) -> Response {
        let t = ui.tokens();
        let size = inp::CONTENT_ICON;
        let slot = Rect::from_center_size(center, vec2(size, size));
        let sense = if disabled { Sense::hover() } else { Sense::click() };
        let r = ui.interact(slot.expand(g::SPACING_HORIZONTAL_XS), id, sense);
        if r.hovered() {
            ui.painter()
                .rect_filled(r.rect, g::BORDER_RADIUS_MEDIUM, t.color(ColorSubtleBackgroundHover));
        }
        paint::icon(ui.painter(), center, icon, r.hovered(), size, paint.trailing);
        r
    }

    fn reveal_icon(ui: &MineralUi<'_, Self>, revealed: bool) -> Icon {
        if revealed { ui.icons().eye_off } else { ui.icons().eye }
    }

    fn text_parts(ui: &mut MineralUi<'_, Self>, parts: &[TextPart]) {
        for part in parts {
            ui.painter()
                .galley(part.pos, std::sync::Arc::clone(&part.galley), part.color);
        }
    }

    fn text_support(
        ui: &mut MineralUi<'_, Self>,
        field: Rect,
        look: &TextLook<'_, Self>,
        support: &TextSupport<'_>,
        paint: &TextPaint,
    ) {
        let t = ui.tokens();
        let dir = ui.i18n().direction();
        let format = crate::typography::format(
            ui.ctx(),
            crate::typography::TypeSpec {
                size: ty::FONT_SIZE_BASE_200,
                line_height: ty::LINE_HEIGHT_BASE_200,
                weight: ty::FONT_WEIGHT_REGULAR,
            },
            Color32::PLACEHOLDER,
        );
        let y = field.bottom() + g::SPACING_VERTICAL_XXS;
        let p = ui.painter().clone();
        let count = support
            .counter
            .map(|c| p.layout_job(LayoutJob::single_section(c.to_owned(), format.clone())));
        let count_w = count.as_ref().map_or(0.0, |g| g.size().x + g::SPACING_HORIZONTAL_S);
        if let Some(text) = support.text {
            let (color, icon) = if support.error {
                let red = t.color(ColorPaletteRedForeground1);
                (red, Some(ui.icons().error_circle))
            } else {
                (paint.support, None)
            };
            // `useSecondaryTextBaseClassName`: the icon hangs in the start padding.
            let indent = icon.map_or(0.0, |_| fd::VALIDATION_ICON + g::SPACING_HORIZONTAL_XS);
            let g = egui_mineral::kit::paint::elided(
                p.ctx(),
                text,
                &format,
                field.width() - indent - count_w,
                support.elide,
            );
            let x = dir.start_x(field, Rangef::new(indent, indent + g.size().x));
            let rect = Rect::from_min_size(pos2(x, y), g.size());
            p.galley(rect.min, g, color);
            let part = if support.error { "validation-message" } else { "hint" };
            semantic::emit(ui.ctx(), None, rect, || {
                SemanticNode::new(look.key.sub(part), Role::Label, text)
            });
            if let Some(icon) = icon {
                let at = dir.start_x(field, Rangef::new(0.0, fd::VALIDATION_ICON));
                let center = pos2(at + fd::VALIDATION_ICON / 2.0, y + ty::LINE_HEIGHT_BASE_200 / 2.0);
                paint::icon(&p, center, icon, true, fd::VALIDATION_ICON, color);
            }
        }
        if let Some(g) = count {
            let x = dir.reversed().start_x(field, Rangef::new(0.0, g.size().x));
            p.galley(pos2(x, y), g, paint.support);
        }
    }
}

// Height of the label block above the container.
fn field_label_top(ui: &MineralUi<'_, Fluent>, look: &TextLook<'_, Fluent>) -> f32 {
    let (above, below) = label_pads(look.style.size);
    above + field_label(look).size_wrapped(ui, f32::INFINITY).y + below
}
