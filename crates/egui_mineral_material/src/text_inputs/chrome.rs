use egui::{Color32, Id, Pos2, Rect, Response, epaint::MarginF32, vec2};
use egui_mineral::{
    icon::Icon,
    text::{TextChrome, TextLive, TextLook, TextMetrics, TextPaint, TextPart},
    widget::MineralUi,
};

use super::text_field::{
    Decor, FieldColors, INPUT_FONT, TextFieldStyle, TextFieldVariant, content_inset, field_h, icon_slot, label_cutout,
    line_h, paint_support, slot_button, support_h, text_top, trailing_icon_size,
};
use crate::{Material, MaterialExt as _, MaterialUiExt as _, motion, spec::defaults::text_field as tf};

/// MD3 text field: Compose `TextField` or `OutlinedTextField` by [`TextFieldStyle::variant`].
pub type TextField<'a> = egui_mineral::text::TextField<'a, Material>;

/// Material setters of [`TextField`].
pub trait TextFieldExt: Sized {
    /// Default [`TextFieldVariant::Filled`].
    #[must_use]
    fn variant(self, variant: TextFieldVariant) -> Self;

    /// Type style of the value and affixes; default [`TypeScale::BodyLarge`](crate::spec::TypeScale::BodyLarge).
    /// Lines past the first are spaced by its line height; the first keeps the 24dp line box.
    #[must_use]
    fn text_style(self, text_style: crate::spec::TypeScale) -> Self;
}

impl TextFieldExt for TextField<'_> {
    fn variant(mut self, variant: TextFieldVariant) -> Self {
        self.style_mut().variant = variant;
        self
    }

    fn text_style(mut self, text_style: crate::spec::TypeScale) -> Self {
        self.style_mut().text_style = Some(text_style);
        self
    }
}

fn label(look: &TextLook<'_, Material>) -> String {
    if look.required && !look.label.is_empty() {
        format!("{}*", look.label)
    } else {
        look.label.to_owned()
    }
}

impl TextChrome for Material {
    type TextStyle = TextFieldStyle;

    fn text_metrics(ui: &MineralUi<'_, Self>, look: &TextLook<'_, Self>) -> TextMetrics {
        let (variant, labeled, density) = (look.style.variant, !look.label.is_empty(), ui.density());
        let scale = look.style.text_style.unwrap_or(INPUT_FONT);
        let single = field_h(density, variant, labeled);
        let extra = (look.lines.max(1) - 1) as f32 * scale.line_height();
        let top = text_top(density, variant, labeled);
        let mut m = TextMetrics::new(
            vec2(tf::MIN_WIDTH, single + extra),
            scale.format(ui.ctx(), Color32::PLACEHOLDER),
        );
        m.margin = MarginF32 {
            top: label_cutout(variant, labeled),
            bottom: if look.support.is_some() { support_h() } else { 0.0 },
            ..MarginF32::ZERO
        };
        m.text = MarginF32 {
            left: content_inset(density, look.leading.is_some()),
            right: content_inset(density, look.trailing),
            top,
            bottom: single - top - line_h(),
        };
        m.affix_gap = tf::AFFIX_PADDING;
        m.trailing = icon_slot(density) / 2.0;
        m
    }

    fn text_frame(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, live: TextLive) -> TextPaint {
        let t = ui.tokens();
        let label = label(look);
        let decor = Decor {
            id: look.id,
            variant: look.style.variant,
            label: &label,
            focused: live.focused,
            floated: live.focused || live.filled,
            error: look.invalid,
            disabled: look.disabled,
            leading: look.leading,
            trailing: look.trailing,
        }
        .paint(ui, field, &t);
        let c = decor.colors;
        // Compose `placeholderOpacity` and `affixOpacity`: hidden under an expanded label.
        let bare = look.label.is_empty();
        let placeholder_alpha = egui_mineral::motion::spring(
            ui.core(),
            look.id.with("placeholder"),
            f32::from(live.focused || bare),
            if live.focused {
                motion::SLOW_EFFECTS
            } else {
                motion::FAST_EFFECTS
            },
        );
        let affix_alpha = egui_mineral::motion::spring(
            ui.core(),
            look.id.with("affix"),
            f32::from(live.focused || bare || live.filled),
            motion::FAST_EFFECTS,
        );
        let mut p = TextPaint::new(c.input, FieldColors::selection(&t));
        p.placeholder = c.placeholder;
        p.affix = c.affix;
        p.trailing = c.trailing;
        p.caret = c.caret;
        p.support = c.supporting;
        p.placeholder_alpha = placeholder_alpha;
        p.affix_alpha = affix_alpha;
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
        slot_button(ui, center, id, icon, paint.trailing, look.disabled)
    }

    fn text_icon(ui: &mut MineralUi<'_, Self>, center: Pos2, icon: Icon, look: &TextLook<'_, Self>, paint: &TextPaint) {
        let size = trailing_icon_size(look.style.variant);
        crate::widget::common::icon(ui.painter(), center, icon, size, paint.trailing);
    }

    fn reveal_icon(ui: &MineralUi<'_, Self>, revealed: bool) -> Icon {
        if revealed {
            ui.icons().visibility_off
        } else {
            ui.icons().visibility
        }
    }

    fn text_parts(ui: &mut MineralUi<'_, Self>, parts: &[TextPart]) {
        for part in parts {
            if let Some(fill) = part.fill {
                ui.painter()
                    .rect_filled(Rect::from_min_size(part.pos, part.galley.size()), 0, fill);
            }
            ui.painter()
                .galley(part.pos, std::sync::Arc::clone(&part.galley), part.color);
        }
    }

    fn text_support(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, paint: &TextPaint) {
        let Some(support) = look.support else { return };
        paint_support(
            ui,
            field,
            support.text,
            support.counter.map(str::to_owned),
            paint.support,
            support.elide.unwrap_or_default(),
        );
    }

    fn text_tooltip(ui: &MineralUi<'_, Self>, response: &Response, tip: &str) {
        crate::communication::PlainTooltip::new(tip).show(ui.rt(), response);
    }
}
