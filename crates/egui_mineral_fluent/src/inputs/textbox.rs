use egui::{Align, Color32, CornerRadius, Id, Pos2, Rect, Stroke, StrokeKind, TextFormat, vec2};
use egui_mineral::{edit::EditEvent, kit::text::BareEdit, widget::MineralUi};

use crate::spec::ColorToken::{
    ColorCompoundBrandStroke, ColorCompoundBrandStrokePressed, ColorNeutralBackground1, ColorNeutralBackground3,
    ColorNeutralForeground1, ColorNeutralForeground3, ColorNeutralForeground4, ColorNeutralForegroundDisabled,
    ColorNeutralStroke1, ColorNeutralStroke1Hover, ColorNeutralStroke1Pressed, ColorNeutralStrokeAccessible,
    ColorNeutralStrokeAccessibleHover, ColorNeutralStrokeAccessiblePressed, ColorNeutralStrokeDisabled,
    ColorPaletteRedBorder2, ColorTransparentStroke, ColorTransparentStrokeInteractive,
};
use crate::{
    Fluent, Size,
    spec::{
        defaults::input as inp,
        tokens::{geometry as g, motion, typography as ty},
    },
    theme::Tokens,
    widget::tween,
};

/// Input `appearance` of [`TextField`](super::TextField), [`SearchBox`](super::SearchBox)
/// and [`SpinButton`](super::SpinButton).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InputAppearance {
    /// `outline`: stroked box on `colorNeutralBackground1`.
    #[default]
    Outline,
    /// `underline`: bottom stroke only.
    Underline,
    /// `filled-darker`: `colorNeutralBackground3` fill.
    FilledDarker,
    /// `filled-lighter`: `colorNeutralBackground1` fill.
    FilledLighter,
}

impl InputAppearance {
    /// Every variant.
    pub const ALL: &'static [Self] = &[Self::Outline, Self::Underline, Self::FilledDarker, Self::FilledLighter];

    const fn filled(self) -> bool {
        matches!(self, Self::FilledDarker | Self::FilledLighter)
    }
}

/// Events of the text fields, read from [`WidgetResponse::output`](egui_mineral::widget::WidgetResponse::output).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldOutput {
    /// Enter pressed as a single-line field lost focus.
    pub submitted: bool,
    /// Focus left the field.
    pub blurred: bool,
    /// End or flush of a buffered edit with
    /// `commit_on_submit`; `None` otherwise.
    pub edit: Option<EditEvent>,
    /// With `commit_on_submit`: typed text not yet written to the value.
    pub pending: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Chrome {
    pub appearance: InputAppearance,
    pub size: Size,
    pub invalid: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Live {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Metrics {
    pub height: f32,
    pub font: f32,
    pub line: f32,
    pub icon: f32,
    pub root: f32,
    pub input: f32,
    pub combined: f32,
    pub gap: f32,
}

impl Chrome {
    // react-input useInputStyles.styles.ts fieldHeights, horizontalPadding, useRootStyles, useContentStyles
    pub(crate) fn metrics(self) -> Metrics {
        match self.size {
            Size::Small => Metrics {
                height: inp::HEIGHT_SMALL,
                font: ty::FONT_SIZE_BASE_200,
                line: ty::LINE_HEIGHT_BASE_200,
                icon: inp::CONTENT_ICON_SMALL,
                root: g::SPACING_HORIZONTAL_S_NUDGE,
                input: g::SPACING_HORIZONTAL_XXS,
                combined: g::SPACING_HORIZONTAL_S,
                gap: g::SPACING_HORIZONTAL_XXS,
            },
            Size::Medium => Metrics {
                height: inp::HEIGHT_MEDIUM,
                font: ty::FONT_SIZE_BASE_300,
                line: ty::LINE_HEIGHT_BASE_300,
                icon: inp::CONTENT_ICON,
                root: g::SPACING_HORIZONTAL_M_NUDGE,
                input: g::SPACING_HORIZONTAL_XXS,
                combined: g::SPACING_HORIZONTAL_M,
                gap: g::SPACING_HORIZONTAL_XXS,
            },
            Size::Large => Metrics {
                height: inp::HEIGHT_LARGE,
                font: ty::FONT_SIZE_BASE_400,
                line: ty::LINE_HEIGHT_BASE_400,
                icon: inp::CONTENT_ICON_LARGE,
                root: g::SPACING_HORIZONTAL_M,
                input: g::SPACING_HORIZONTAL_S_NUDGE,
                combined: g::SPACING_HORIZONTAL_M + g::SPACING_HORIZONTAL_S_NUDGE,
                gap: g::SPACING_HORIZONTAL_S_NUDGE,
            },
        }
    }

    pub(crate) fn text_format(self, ctx: &egui::Context, t: &Tokens) -> TextFormat {
        let m = self.metrics();
        let color = if self.disabled {
            ColorNeutralForegroundDisabled
        } else {
            ColorNeutralForeground1
        };
        crate::typography::format(
            ctx,
            crate::typography::TypeSpec {
                size: m.font,
                line_height: m.line,
                weight: ty::FONT_WEIGHT_REGULAR,
            },
            t.color(color),
        )
    }

    pub(crate) fn placeholder_color(self, t: &Tokens) -> Color32 {
        t.color(if self.disabled {
            ColorNeutralForegroundDisabled
        } else {
            ColorNeutralForeground4
        })
    }

    pub(crate) fn icon_color(self, t: &Tokens) -> Color32 {
        t.color(if self.disabled {
            ColorNeutralForegroundDisabled
        } else {
            ColorNeutralForeground3
        })
    }
}

// react-input useInputStyles.styles.ts root, outline/underline/filled and their `Interactive` states, invalid,
// disabled; the focus underline is `::after`.
pub(crate) fn paint_frame(ui: &MineralUi<'_, Fluent>, id: Id, rect: Rect, c: Chrome, live: Live, t: &Tokens) {
    let p = ui.painter();
    let engaged = live.pressed || live.focused;
    let pick = |rest, hover, active| {
        t.color(if engaged {
            active
        } else if live.hovered {
            hover
        } else {
            rest
        })
    };
    let radius = match c.appearance {
        InputAppearance::Underline => CornerRadius::ZERO,
        _ => CornerRadius::from(g::BORDER_RADIUS_MEDIUM),
    };
    let fill = match c.appearance {
        _ if c.disabled => Color32::TRANSPARENT,
        InputAppearance::Outline | InputAppearance::FilledLighter => t.color(ColorNeutralBackground1),
        InputAppearance::FilledDarker => t.color(ColorNeutralBackground3),
        InputAppearance::Underline => Color32::TRANSPARENT,
    };
    let bottom = if c.disabled {
        t.color(ColorNeutralStrokeDisabled)
    } else {
        pick(
            ColorNeutralStrokeAccessible,
            ColorNeutralStrokeAccessibleHover,
            ColorNeutralStrokeAccessiblePressed,
        )
    };
    let side = if c.disabled {
        t.color(ColorNeutralStrokeDisabled)
    } else if c.appearance.filled() {
        t.color(if live.hovered || live.focused {
            ColorTransparentStrokeInteractive
        } else {
            ColorTransparentStroke
        })
    } else {
        pick(
            ColorNeutralStroke1,
            ColorNeutralStroke1Hover,
            ColorNeutralStroke1Pressed,
        )
    };
    let (side, bottom) = if c.invalid && !c.disabled && !live.focused {
        let red = t.color(ColorPaletteRedBorder2);
        (red, red)
    } else {
        (side, bottom)
    };
    p.rect_filled(rect, radius, fill);
    let stroke = |color| Stroke::new(g::STROKE_WIDTH_THIN, color);
    if c.appearance == InputAppearance::Underline {
        p.hline(
            rect.x_range(),
            rect.bottom() - g::STROKE_WIDTH_THIN / 2.0,
            stroke(bottom),
        );
    } else {
        p.rect_stroke(rect, radius, stroke(side), StrokeKind::Inside);
        p.with_clip_rect(Rect::from_min_max(
            Pos2::new(rect.left(), rect.bottom() - g::STROKE_WIDTH_THIN),
            rect.max,
        ))
        .rect_stroke(rect, radius, stroke(bottom), StrokeKind::Inside);
    }
    if c.disabled {
        return;
    }
    let (d, curve) = if live.focused {
        (motion::DURATION_NORMAL, motion::CURVE_DECELERATE_MID)
    } else {
        (motion::DURATION_ULTRA_FAST, motion::CURVE_ACCELERATE_MID)
    };
    let k = tween::tween(ui.core(), id.with("underline"), f32::from(live.focused), d, curve);
    if k > 0.0 {
        let color = t.color(if live.pressed {
            ColorCompoundBrandStrokePressed
        } else {
            ColorCompoundBrandStroke
        });
        let w = rect.width() * k;
        let x = rect.center().x - w / 2.0;
        let band = Rect::from_min_size(
            Pos2::new(x, rect.bottom() - inp::FOCUS_UNDERLINE),
            vec2(w, inp::FOCUS_UNDERLINE),
        );
        p.rect_filled(band, 0.0, color);
    }
}

pub(crate) struct Pads {
    pub start: f32,
    pub end: f32,
}

// Horizontal room of the text between the contents: `padding` of the root, the input and the gap.
// Which content slots around the text are filled.
#[derive(Clone, Copy)]
pub(crate) struct Slots {
    pub before: bool,
    pub after: bool,
}

pub(crate) fn pads(m: &Metrics, slots: Slots) -> Pads {
    let side = |content: bool| {
        if content {
            m.root + m.icon + m.gap + m.input
        } else {
            m.combined
        }
    };
    Pads {
        start: side(slots.before),
        end: side(slots.after),
    }
}

// Core frameless editor: brand selection, single-line text centered in `rect`.
pub(crate) fn edit(id: Id, rect: Rect, format: TextFormat, t: &Tokens, rows: Option<usize>) -> BareEdit {
    let selection = t.color(ColorCompoundBrandStroke).gamma_multiply(0.4);
    BareEdit::new(id, rect, format, selection)
        .rows(rows)
        .v_align(if rows.is_some() { Align::Min } else { Align::Center })
}
