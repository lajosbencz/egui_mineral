use crate::Material;
use crate::MaterialUiExt as _;
use crate::Rt;
use crate::adaptive::Density;
use egui_mineral::i18n::DirectionExt as _;
use egui_mineral::i18n::Sides;
use egui_mineral::kit::text::BareEdit;
pub(crate) use egui_mineral::kit::text::submitted;
use egui_mineral::semantic::KeyedSalt;
use egui_mineral::widget::MineralUi;
use std::sync::Arc;

use egui::{
    Color32, FontId, Galley, Id, Painter, Pos2, Rangef, Rect, Response, Shape, Stroke, StrokeKind, TextFormat, Ui,
    Vec2,
    epaint::MarginF32,
    pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_mineral::layout::Measure;
use egui_mineral::widget::Availability;
use egui_mineral::{
    i18n::Direction,
    semantic::{self, SemanticNode},
};

use crate::widget::common;
use crate::widget::parts;
use crate::{
    Icon, motion,
    spec::{
        ColorRole, TypeScale,
        defaults::text_field as tf,
        tokens::{filled_text_field, outlined_text_field, small_icon_button},
    },
    tokens::Tokens,
};

/// Compose `TextField` and `OutlinedTextField` styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TextFieldVariant {
    #[default]
    /// `TextField`: filled container, bottom indicator line.
    Filled,
    /// `OutlinedTextField`: outline with the label in its notch.
    Outlined,
}

/// Material look of a [`TextField`](super::TextField), set with [`TextFieldExt`](super::TextFieldExt).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TextFieldStyle {
    /// Container style.
    pub variant: TextFieldVariant,
    /// Type style of the value and affixes; `None` [`TypeScale::BodyLarge`].
    pub text_style: Option<TypeScale>,
}

pub(crate) const INPUT_FONT: TypeScale = filled_text_field::INPUT_FONT;
const LABEL_FONT: TypeScale = filled_text_field::LABEL_FONT;
// Compose bodySmall
const SMALL_FONT: TypeScale = filled_text_field::SUPPORTING_FONT;

// Compose MinHeight, shrunk by density down to the label and one input line with padding.
pub(crate) fn field_h(density: Density, variant: TextFieldVariant, labeled: bool) -> f32 {
    let content = match (variant, labeled) {
        (TextFieldVariant::Filled, true) => {
            tf::LABEL_VERTICAL_PADDING
                + SMALL_FONT.line_height().max(tf::MIN_FOCUSED_LABEL_LINE_HEIGHT)
                + line_h()
                + 4.0
        }
        _ => line_h() + 8.0,
    };
    density.dense_to(tf::MIN_HEIGHT, content)
}

// Compose MinTextLineHeight
pub(crate) fn line_h() -> f32 {
    INPUT_FONT.line_height().max(tf::MIN_TEXT_LINE_HEIGHT)
}

fn small_line_h() -> f32 {
    SMALL_FONT.line_height().max(tf::MIN_SUPPORTING_LINE_HEIGHT)
}

pub(crate) fn support_h() -> f32 {
    tf::SUPPORTING_TOP_PADDING + small_line_h()
}

// Compose topPaddingForLabelCutout, BodySmall, minimizedLabelHalfHeight
pub(crate) fn label_cutout(variant: TextFieldVariant, labeled: bool) -> f32 {
    match variant {
        TextFieldVariant::Outlined if labeled => SMALL_FONT.line_height() / 2.0,
        TextFieldVariant::Filled | TextFieldVariant::Outlined => 0.0,
    }
}

pub(crate) fn measure(container: Vec2, variant: TextFieldVariant, labeled: bool, support: bool) -> Measure {
    Measure::new(container).margin(MarginF32 {
        top: label_cutout(variant, labeled),
        bottom: if support { support_h() } else { 0.0 },
        ..MarginF32::ZERO
    })
}

// Compose textPosition
pub(crate) fn text_top(density: Density, variant: TextFieldVariant, labeled: bool) -> f32 {
    let h = field_h(density, variant, labeled);
    match variant {
        TextFieldVariant::Filled if labeled => {
            // Density shrink moves filled content up by half of it.
            let lift = (tf::MIN_HEIGHT - h) / 2.0;
            tf::LABEL_VERTICAL_PADDING + SMALL_FONT.line_height().max(tf::MIN_FOCUSED_LABEL_LINE_HEIGHT) - lift
        }
        TextFieldVariant::Filled | TextFieldVariant::Outlined => (h - line_h()) / 2.0,
    }
}

// Compose minimumInteractiveComponentSize, shrunk by density down to the icon with padding.
pub(crate) fn icon_slot(density: Density) -> f32 {
    crate::adaptive::min_interactive(density).max(small_icon_button::ICON_SIZE + 8.0)
}

pub(crate) fn trailing_icon_size(variant: TextFieldVariant) -> f32 {
    match variant {
        TextFieldVariant::Filled => filled_text_field::TRAILING_ICON_SIZE,
        TextFieldVariant::Outlined => outlined_text_field::TRAILING_ICON_SIZE,
    }
}

// Compose textFieldHorizontalIconPadding
pub(crate) fn content_inset(density: Density, icon: bool) -> f32 {
    if icon {
        let slot = icon_slot(density);
        let icon_padding = ((slot - small_icon_button::ICON_SIZE) / 2.0).max(0.0);
        slot + (tf::PADDING - icon_padding).max(0.0)
    } else {
        tf::PADDING
    }
}

// Compose TextFieldColors
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldColors {
    pub container: Color32,
    /// Filled active indicator or outline.
    pub indicator: Color32,
    pub label: Color32,
    pub input: Color32,
    pub placeholder: Color32,
    pub affix: Color32,
    pub leading: Color32,
    pub trailing: Color32,
    pub supporting: Color32,
    pub caret: Color32,
}

impl FieldColors {
    fn lerp(self, to: Self, k: f32) -> Self {
        let l = |a: Color32, b: Color32| a.lerp_to_gamma(b, k);
        Self {
            container: l(self.container, to.container),
            indicator: l(self.indicator, to.indicator),
            label: l(self.label, to.label),
            input: l(self.input, to.input),
            placeholder: l(self.placeholder, to.placeholder),
            affix: l(self.affix, to.affix),
            leading: l(self.leading, to.leading),
            trailing: l(self.trailing, to.trailing),
            supporting: l(self.supporting, to.supporting),
            caret: l(self.caret, to.caret),
        }
    }
}

impl FieldColors {
    pub(crate) fn selection(t: &Tokens) -> Color32 {
        t.role_alpha(tf::SELECTION_COLOR, tf::SELECTION_OPACITY)
    }
}

// Editors that own arrow keys (list or stepper navigation) keep them from egui's focus navigation.
#[cfg(feature = "extras")]
pub(crate) const fn editor_keys(escape: bool) -> egui::EventFilter {
    egui::EventFilter {
        tab: false,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FieldState {
    pub focused: bool,
    pub hovered: bool,
    pub error: bool,
    pub disabled: bool,
}

/// Token colors of the text field token module `$m` in state `$s`; `$ind` are the indicator (filled
/// active indicator or outline) roles in `pick` order.
macro_rules! field_colors {
    ($m:ident, $s:expr, $t:expr, $container:expr, $ind_dis:ident, $ind_dis_a:ident, [$($ind:ident),*]) => {{
        use $m as m;
        let s: FieldState = $s;
        let t: &Tokens = $t;
        // `[error focused, error hovered, error, focused, hovered, rest]`.
        let pick = |roles: [ColorRole; 6]| {
            t.role(roles[match (s.error, s.focused, s.hovered) {
                (true, true, _) => 0,
                (true, false, true) => 1,
                (true, false, false) => 2,
                (false, true, _) => 3,
                (false, false, true) => 4,
                (false, false, false) => 5,
            }])
        };
        if s.disabled {
            FieldColors {
                container: $container,
                indicator: t.role_alpha(m::$ind_dis, m::$ind_dis_a),
                label: t.role_alpha(m::DISABLED_LABEL_COLOR, m::DISABLED_LABEL_OPACITY),
                input: t.role_alpha(m::DISABLED_INPUT_COLOR, m::DISABLED_INPUT_OPACITY),
                placeholder: t.role_alpha(m::DISABLED_INPUT_COLOR, m::DISABLED_INPUT_OPACITY),
                affix: t.role_alpha(m::INPUT_PREFIX_COLOR, m::DISABLED_INPUT_OPACITY),
                leading: t.role_alpha(m::DISABLED_LEADING_ICON_COLOR, m::DISABLED_LEADING_ICON_OPACITY),
                trailing: t.role_alpha(m::DISABLED_TRAILING_ICON_COLOR, m::DISABLED_TRAILING_ICON_OPACITY),
                supporting: t.role_alpha(m::DISABLED_SUPPORTING_COLOR, m::DISABLED_SUPPORTING_OPACITY),
                caret: Color32::TRANSPARENT,
            }
        } else {
            FieldColors {
                container: $container,
                indicator: pick([$(m::$ind),*]),
                label: pick([
                    m::ERROR_FOCUS_LABEL_COLOR,
                    m::ERROR_HOVER_LABEL_COLOR,
                    m::ERROR_LABEL_COLOR,
                    m::FOCUS_LABEL_COLOR,
                    m::HOVER_LABEL_COLOR,
                    m::LABEL_COLOR,
                ]),
                input: pick([
                    m::ERROR_FOCUS_INPUT_COLOR,
                    m::ERROR_HOVER_INPUT_COLOR,
                    m::ERROR_INPUT_COLOR,
                    m::FOCUS_INPUT_COLOR,
                    m::HOVER_INPUT_COLOR,
                    m::INPUT_COLOR,
                ]),
                placeholder: t.role(m::INPUT_PLACEHOLDER_COLOR),
                affix: t.role(m::INPUT_PREFIX_COLOR),
                leading: pick([
                    m::ERROR_FOCUS_LEADING_ICON_COLOR,
                    m::ERROR_HOVER_LEADING_ICON_COLOR,
                    m::ERROR_LEADING_ICON_COLOR,
                    m::FOCUS_LEADING_ICON_COLOR,
                    m::HOVER_LEADING_ICON_COLOR,
                    m::LEADING_ICON_COLOR,
                ]),
                trailing: pick([
                    m::ERROR_FOCUS_TRAILING_ICON_COLOR,
                    m::ERROR_HOVER_TRAILING_ICON_COLOR,
                    m::ERROR_TRAILING_ICON_COLOR,
                    m::FOCUS_TRAILING_ICON_COLOR,
                    m::HOVER_TRAILING_ICON_COLOR,
                    m::TRAILING_ICON_COLOR,
                ]),
                supporting: pick([
                    m::ERROR_FOCUS_SUPPORTING_COLOR,
                    m::ERROR_HOVER_SUPPORTING_COLOR,
                    m::ERROR_SUPPORTING_COLOR,
                    m::FOCUS_SUPPORTING_COLOR,
                    m::HOVER_SUPPORTING_COLOR,
                    m::SUPPORTING_COLOR,
                ]),
                caret: t.role(if s.error { m::ERROR_FOCUS_CARET_COLOR } else { m::CARET_COLOR }),
            }
        }
    }};
}

// Compose TextFieldDefaults.colors, OutlinedTextFieldDefaults.colors
pub(crate) fn colors(variant: TextFieldVariant, s: FieldState, t: &Tokens) -> FieldColors {
    match variant {
        TextFieldVariant::Filled => {
            let container = if s.disabled {
                tf::FILLED_DISABLED_CONTAINER_COLOR
            } else {
                filled_text_field::CONTAINER_COLOR
            };
            field_colors!(
                filled_text_field,
                s,
                t,
                t.role(container),
                DISABLED_ACTIVE_INDICATOR_COLOR,
                DISABLED_ACTIVE_INDICATOR_OPACITY,
                [
                    ERROR_FOCUS_ACTIVE_INDICATOR_COLOR,
                    ERROR_HOVER_ACTIVE_INDICATOR_COLOR,
                    ERROR_ACTIVE_INDICATOR_COLOR,
                    FOCUS_ACTIVE_INDICATOR_COLOR,
                    HOVER_ACTIVE_INDICATOR_COLOR,
                    ACTIVE_INDICATOR_COLOR
                ]
            )
        }
        TextFieldVariant::Outlined => field_colors!(
            outlined_text_field,
            s,
            t,
            Color32::TRANSPARENT,
            DISABLED_OUTLINE_COLOR,
            DISABLED_OUTLINE_OPACITY,
            [
                ERROR_FOCUS_OUTLINE_COLOR,
                ERROR_HOVER_OUTLINE_COLOR,
                ERROR_OUTLINE_COLOR,
                FOCUS_OUTLINE_COLOR,
                HOVER_OUTLINE_COLOR,
                OUTLINE_COLOR
            ]
        ),
    }
}

fn indicator_widths(variant: TextFieldVariant) -> (f32, f32) {
    match variant {
        TextFieldVariant::Filled => (
            filled_text_field::ACTIVE_INDICATOR_HEIGHT,
            filled_text_field::FOCUS_ACTIVE_INDICATOR_HEIGHT,
        ),
        TextFieldVariant::Outlined => (
            outlined_text_field::OUTLINE_WIDTH,
            outlined_text_field::FOCUS_OUTLINE_WIDTH,
        ),
    }
}

pub(crate) fn line_galley(p: &Painter, text: &str, scale: TypeScale, color: Color32, max_width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), scale.format(p.ctx(), color));
    job.wrap = TextWrapping::truncate_at_width(max_width.max(0.0));
    p.layout_job(job)
}

pub use egui_mineral::layout::Elide;

// One line of `text` at most `max_width` wide, `elide` choosing what overflow drops.
pub(crate) fn elided_galley(
    p: &Painter,
    text: &str,
    scale: TypeScale,
    color: Color32,
    max_width: f32,
    elide: Elide,
) -> Arc<Galley> {
    egui_mineral::kit::paint::elided(p.ctx(), text, &scale.format(p.ctx(), color), max_width, elide)
}

// Compose bodyLarge, bodySmall, lerp(TextStyle)
fn label_format(ctx: &egui::Context, k: f32, color: Color32) -> TextFormat {
    let (from, to) = (LABEL_FONT.spec(), SMALL_FONT.spec());
    let lerp = |a: f32, b: f32| egui::lerp(a..=b, k);
    let line = lerp(
        from.line_height.max(tf::MIN_TEXT_LINE_HEIGHT),
        to.line_height.max(tf::MIN_FOCUSED_LABEL_LINE_HEIGHT),
    );
    TextFormat {
        font_id: FontId::new(lerp(from.size, to.size), LABEL_FONT.font(ctx).family),
        extra_letter_spacing: lerp(from.tracking, to.tracking),
        line_height: Some(line),
        ..TextFormat::simple(LABEL_FONT.font(ctx), color)
    }
}

pub(crate) struct Decor<'a> {
    pub id: Id,
    pub variant: TextFieldVariant,
    pub label: &'a str,
    pub focused: bool,
    /// Compose `labelProgress` target: focused or not empty.
    pub floated: bool,
    pub error: bool,
    pub disabled: bool,
    pub leading: Option<Icon>,
    pub trailing: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct DecorOut {
    /// Content span on screen.
    pub span: egui::Rangef,
    /// Top of the first input line box.
    pub text_top: f32,
    /// Label progress (0 expanded, 1 minimized).
    #[cfg(feature = "extras")]
    pub k: f32,
    pub colors: FieldColors,
}

impl Decor<'_> {
    fn colors(&self, ui: &MineralUi<'_, Material>, field: Rect, t: &Tokens) -> FieldColors {
        let state = FieldState {
            focused: false,
            hovered: !self.disabled && ui.rect_contains_pointer(field),
            error: self.error,
            disabled: self.disabled,
        };
        let focus = egui_mineral::motion::spring(
            ui.core(),
            self.id.with("focus"),
            f32::from(self.focused),
            motion::FAST_EFFECTS,
        );
        let focused = FieldState { focused: true, ..state };
        colors(self.variant, state, t).lerp(colors(self.variant, focused, t), focus)
    }

    pub(crate) fn paint(&self, ui: &MineralUi<'_, Material>, field: Rect, t: &Tokens) -> DecorOut {
        let rt = ui.rt();
        let dir = rt.i18n().direction();
        let labeled = !self.label.is_empty();
        let k = egui_mineral::motion::spring(
            rt.core(),
            self.id.with("label"),
            f32::from(self.floated),
            motion::FAST_SPATIAL,
        );
        let colors = self.colors(ui, field, t);
        let (lead, trail) = (
            content_inset(ui.density(), self.leading.is_some()),
            content_inset(ui.density(), self.trailing),
        );
        let Sides { left, right } = dir.sides(lead, trail);
        let (start, end) = (field.left() + left, field.right() - right);
        let (rest_w, focus_w) = indicator_widths(self.variant);
        let width = egui_mineral::motion::spring(
            rt.core(),
            self.id.with("indicator"),
            if self.focused && !self.disabled {
                focus_w
            } else {
                rest_w
            },
            motion::FAST_SPATIAL,
        );

        let p = ui.painter();
        let outlined = self.variant == TextFieldVariant::Outlined;
        let shape = match self.variant {
            TextFieldVariant::Filled => filled_text_field::CONTAINER_SHAPE,
            TextFieldVariant::Outlined => outlined_text_field::CONTAINER_SHAPE,
        }
        .corner_radius(&t.shape, dir);
        p.rect_filled(field, shape, colors.container);

        let lay = LabelLayout {
            dir,
            k,
            lead,
            start,
            end,
        };
        let gap = if labeled {
            self.paint_label(ui.density(), p, field, &lay, &colors)
        } else {
            None
        };
        if outlined {
            let r = f32::from(shape.nw);
            outline_with_gap(p, field, r, gap, Stroke::new(width, colors.indicator));
        } else {
            let line = Rect::from_min_max(pos2(field.left(), field.bottom() - width), field.max);
            p.rect_filled(line, 0, colors.indicator);
        }
        if let Some(icon) = self.leading {
            let slot = icon_slot(ui.density()) / 2.0;
            let x = dir.start_x(field, Rangef::point(slot));
            let size = match self.variant {
                TextFieldVariant::Filled => filled_text_field::LEADING_ICON_SIZE,
                TextFieldVariant::Outlined => outlined_text_field::LEADING_ICON_SIZE,
            };
            common::icon(p, pos2(x, field.center().y), icon, size, colors.leading);
        }
        let text_top = field.top() + text_top(ui.density(), self.variant, labeled);
        DecorOut {
            span: egui::Rangef::new(start, end),
            text_top,
            #[cfg(feature = "extras")]
            k,
            colors,
        }
    }

    fn paint_label(
        &self,
        density: Density,
        p: &Painter,
        field: Rect,
        lay: &LabelLayout,
        colors: &FieldColors,
    ) -> Option<(f32, f32)> {
        let LabelLayout {
            dir,
            k,
            lead,
            start,
            end,
        } = *lay;
        let ctx = p.ctx();
        let outlined = self.variant == TextFieldVariant::Outlined;
        // Single-line container height; content of taller fields stays at its top.
        let h = field_h(density, self.variant, true).min(field.height());
        // Density shrink; filled content moves up by half of it.
        let lift = (tf::MIN_HEIGHT - field_h(density, self.variant, true)) / 2.0;
        // Outlined labels minimize to the padding, over a leading icon too.
        let min_x = if outlined { tf::PADDING } else { lead };
        let label_x = egui::lerp(lead..=min_x, k);
        let mut gap = None;
        let min_span = if outlined {
            field.width() - 2.0 * tf::PADDING
        } else {
            end - start
        };
        let span = egui::lerp((end - start)..=min_span, k);
        let mut job = LayoutJob::single_section(self.label.to_owned(), label_format(ctx, k, colors.label));
        job.wrap = TextWrapping::truncate_at_width(span.max(0.0));
        let galley = p.layout_job(job);
        let lh = galley.size().y;
        let rest_y = field.top() + (h - lh) / 2.0;
        let min_y = if outlined {
            field.top() - lh / 2.0
        } else {
            field.top() + tf::LABEL_VERTICAL_PADDING - lift
        };
        let x = dir.start_x(field, Rangef::new(label_x, label_x + galley.size().x));
        let w = galley.size().x * k.max(0.0);
        if outlined && w > 0.0 {
            // `outlineCutout`: centered on the minimized label.
            let x0 = dir.start_x(field, Rangef::new(min_x, min_x + w));
            gap = Some((x0 - tf::CUTOUT_PADDING, x0 + w + tf::CUTOUT_PADDING));
        }
        p.galley(pos2(x, egui::lerp(rest_y..=min_y, k)), galley, colors.label);
        gap
    }
}

#[derive(Clone, Copy)]
struct LabelLayout {
    dir: Direction,
    k: f32,
    lead: f32,
    start: f32,
    end: f32,
}

// Compose IconButton
pub(crate) fn slot_button(
    ui: &mut MineralUi<'_, Material>,
    center: Pos2,
    id: Id,
    icon: Icon,
    color: Color32,
    disabled: bool,
) -> Response {
    let part = parts::IconPart::small(icon, color, Availability::disabled_if(disabled));
    let rect = Rect::from_center_size(center, part.layer);
    parts::icon_part(ui, rect, id, egui::Sense::click(), &part)
}

pub(crate) fn paint_support(
    ui: &MineralUi<'_, Material>,
    field: Rect,
    text: Option<&str>,
    counter: Option<String>,
    color: Color32,
    elide: Elide,
) {
    let rt = ui.rt();
    let dir = rt.i18n().direction();
    let y = field.bottom() + tf::SUPPORTING_TOP_PADDING;
    let p = ui.painter();
    let span = field.width() - 2.0 * tf::PADDING;
    let count = counter.map(|n| line_galley(p, &n, SMALL_FONT, color, span));
    let count_w = count.as_ref().map_or(0.0, |g| g.size().x + tf::PADDING);
    if let Some(s) = text {
        let g = elided_galley(p, s, SMALL_FONT, color, span - count_w, elide);
        let x = dir.start_x(field, Rangef::new(tf::PADDING, tf::PADDING + g.size().x));
        p.galley(pos2(x, y), g, color);
    }
    if let Some(g) = count {
        let x = dir
            .reversed()
            .start_x(field, Rangef::new(tf::PADDING, tf::PADDING + g.size().x));
        p.galley(pos2(x, y), g, color);
    }
}

pub(crate) fn emit_part(ctx: &egui::Context, r: &Response, node: impl FnOnce() -> SemanticNode) {
    semantic::emit(ctx, Some(r.id), r.rect, node);
}

#[cfg(feature = "extras")]
pub(crate) fn counter(rt: &Rt, count: usize, max: usize) -> String {
    egui_mineral::text::counter(rt.i18n(), count, max)
}

// Shared with the composites built on the field.
#[derive(Clone, Debug, Default)]
pub(crate) struct FieldChrome {
    pub(crate) style: TextFieldStyle,
    pub(crate) dress: egui_mineral::text::TextDress,
}

impl FieldChrome {
    // Error message, else supporting text.
    pub(crate) fn support_text(&self) -> Option<&str> {
        self.dress.error.as_deref().or(self.dress.supporting.as_deref())
    }

    // Style and label visibility only, for a part field of a composite.
    #[cfg(feature = "extras")]
    pub(crate) fn label_only(&self) -> Self {
        let mut dress = egui_mineral::text::TextDress::default();
        dress.label_visible = self.dress.label_visible;
        Self {
            style: self.style,
            dress,
        }
    }
}

pub(crate) trait WithChrome {
    fn chrome(self, chrome: FieldChrome) -> Self;
}

impl WithChrome for super::TextField<'_> {
    fn chrome(self, chrome: FieldChrome) -> Self {
        self.style(chrome.style).dress(chrome.dress)
    }
}

pub(crate) fn show_tooltip(chrome: &FieldChrome, rt: &Rt, response: &Response) {
    if let Some(tip) = &chrome.dress.tooltip {
        crate::communication::PlainTooltip::new(tip.clone()).show(rt, response);
    }
}

/// `variant`, `supporting`, `error`, `maybe_error`, `tooltip` and (unless `no_icon`) `icon` builders over a
/// `chrome: FieldChrome` field.
macro_rules! field_chrome_setters {
    () => {
        $crate::text_inputs::text_field::field_chrome_setters!(no_icon);

        /// Leading icon.
        pub fn icon(mut self, icon: impl Into<$crate::Icon>) -> Self {
            self.chrome.dress.icon = Some(icon.into());
            self
        }
    };
    (text) => {
        $crate::text_inputs::text_field::field_chrome_setters!(text chrome);
    };
    (text $($path:ident).+) => {
        $crate::text_inputs::text_field::field_chrome_setters!(affix $($path).+);

        /// Hint shown while empty.
        pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
            self.$($path).+.dress.placeholder = Some(placeholder.into());
            self
        }

        /// Character limit, with a counter below the field.
        pub fn max_chars(mut self, max_chars: usize) -> Self {
            self.$($path).+.dress.max_chars = Some(max_chars);
            self
        }
    };
    (affix) => {
        $crate::text_inputs::text_field::field_chrome_setters!(affix chrome);
    };
    (affix $($path:ident).+) => {
        /// Type style of the value and affixes; default [`TypeScale::BodyLarge`]($crate::spec::TypeScale::BodyLarge).
        /// Lines past the first are spaced by its line height; the first keeps the 24dp line box.
        pub fn text_style(mut self, text_style: $crate::spec::TypeScale) -> Self {
            self.$($path).+.style.text_style = Some(text_style);
            self
        }

        /// Text before the input, e.g. a currency sign.
        pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
            self.$($path).+.dress.prefix = Some(prefix.into());
            self
        }

        /// Text after the input, e.g. a unit.
        pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
            self.$($path).+.dress.suffix = Some(suffix.into());
            self
        }

        /// `false` hides the label but keeps it as the accessible name; default `true`.
        pub fn label_visible(mut self, label_visible: bool) -> Self {
            self.$($path).+.dress.label_visible = label_visible;
            self
        }
    };
    (align) => {
        /// Reading-order edge the value aligns to, edited and displayed; default
        /// [`Edge::Start`]($crate::egui_mineral::layout::Edge::Start).
        pub fn text_align(mut self, text_align: $crate::egui_mineral::layout::Edge) -> Self {
            self.chrome.dress.text_align = Some(text_align);
            self
        }
    };
    (variant) => {
        /// Default [`TextFieldVariant::Filled`]($crate::text_inputs::TextFieldVariant::Filled).
        pub fn variant(mut self, variant: $crate::text_inputs::TextFieldVariant) -> Self {
            self.chrome.style.variant = variant;
            self
        }
    };
    (no_icon) => {
        $crate::text_inputs::text_field::field_chrome_setters!(variant);

        /// Helper text below the field; replaced by an error.
        pub fn supporting(mut self, supporting: impl Into<String>) -> Self {
            self.chrome.dress.supporting = Some(supporting.into());
            self
        }

        /// [`PlainTooltip`]($crate::communication::PlainTooltip) on hover; also the field's accessible
        /// description.
        pub fn tooltip(mut self, text: impl Into<String>) -> Self {
            self.chrome.dress.tooltip = Some(text.into());
            self
        }

        $crate::widget::error_setters! {
            /// Error colors; `message` replaces the supporting text.
            |s| s.chrome.dress.error
        }
    };
}
pub(crate) use field_chrome_setters;

pub(crate) fn field_id(ui: &Ui, id_salt: &KeyedSalt) -> Id {
    ui.make_persistent_id(id_salt.id_salt())
}

// Core frameless editor with field caret and selection colors.
pub(crate) fn bare_edit(id: Id, rect: Rect, format: TextFormat, colors: &FieldColors, t: &Tokens) -> BareEdit {
    BareEdit::new(id, rect, format, FieldColors::selection(t)).caret(colors.caret)
}

#[cfg(feature = "extras")]
pub(crate) struct AffixCx<'a> {
    pub chrome: &'a FieldChrome,
    pub labeled: bool,
    pub base: Id,
    pub focused: bool,
    pub empty: bool,
    pub lines: usize,
}

impl DecorOut {
    // The content span narrowed to `rect`.
    #[cfg(feature = "extras")]
    pub(crate) fn within(self, rect: Rect) -> Self {
        Self {
            span: Rangef::new(rect.left(), rect.right()),
            ..self
        }
    }
}

// Width the prefix and suffix take of a `span` wide content area.
#[cfg(feature = "extras")]
pub(crate) fn affix_room(ui: &MineralUi<'_, Material>, chrome: &FieldChrome, span: f32) -> f32 {
    let style = chrome.style.text_style.unwrap_or(INPUT_FONT);
    let room = |s: &Option<String>| {
        s.as_deref().map_or(0.0, |s| {
            line_galley(ui.painter(), s, style, Color32::PLACEHOLDER, span).size().x + tf::AFFIX_PADDING
        })
    };
    room(&chrome.dress.prefix) + room(&chrome.dress.suffix)
}

#[cfg(feature = "extras")]
// Affixes and placeholder in the content span; the editor rect they leave.
pub(crate) fn paint_affixes(ui: &MineralUi<'_, Material>, decor: &DecorOut, cx: &AffixCx<'_>) -> Rect {
    let AffixCx {
        chrome,
        labeled,
        base,
        focused,
        empty,
        lines,
    } = *cx;
    let rt = ui.rt();
    let style = chrome.style.text_style.unwrap_or(INPUT_FONT);
    let colors = decor.colors;
    // Compose `placeholderOpacity` and `affixOpacity`: hidden under an expanded label.
    let shown_unfocused = !labeled;
    let placeholder_alpha = egui_mineral::motion::spring(
        rt.core(),
        base.with("placeholder"),
        f32::from(focused || shown_unfocused),
        if focused {
            motion::SLOW_EFFECTS
        } else {
            motion::FAST_EFFECTS
        },
    );
    let affix_alpha = egui_mineral::motion::spring(
        rt.core(),
        base.with("affix"),
        f32::from(focused || shown_unfocused || !empty),
        motion::FAST_EFFECTS,
    );
    let dir = rt.i18n().direction();
    let p = ui.painter().clone();
    let affix = |s: &Option<String>| {
        s.as_deref()
            .map(|s| line_galley(&p, s, style, colors.affix, decor.span.span()))
    };
    let (prefix, suffix) = (affix(&chrome.dress.prefix), affix(&chrome.dress.suffix));
    let room = |g: &Option<Arc<Galley>>| g.as_ref().map_or(0.0, |g| g.size().x + tf::AFFIX_PADDING);
    let (lead_room, trail_room) = (room(&prefix), room(&suffix));
    let Sides { left, right } = dir.sides(lead_room, trail_room);
    let (x0, x1) = (decor.span.min + left, decor.span.max - right);
    let text_rect = Rect::from_min_max(
        pos2(x0, decor.text_top),
        pos2(
            x1.max(x0),
            decor.text_top + line_h() + (lines - 1) as f32 * style.line_height(),
        ),
    );
    let fade = |c: Color32, a: f32| c.gamma_multiply(a.clamp(0.0, 1.0));
    if affix_alpha > 0.0 {
        if let Some(g) = prefix {
            let x = dir.span_x(decor.span, Rangef::new(0.0, 0.0 + g.size().x));
            p.galley(pos2(x, decor.text_top), g, fade(colors.affix, affix_alpha));
        }
        if let Some(g) = suffix {
            let x = dir.reversed().span_x(decor.span, Rangef::new(0.0, 0.0 + g.size().x));
            p.galley(pos2(x, decor.text_top), g, fade(colors.affix, affix_alpha));
        }
    }
    if let (Some(ph), true) = (&chrome.dress.placeholder, empty && placeholder_alpha > 0.0) {
        let g = line_galley(&p, ph, style, colors.placeholder, text_rect.width());
        let x = dir.start_x(text_rect, Rangef::new(0.0, 0.0 + g.size().x));
        p.galley(pos2(x, text_rect.top()), g, fade(colors.placeholder, placeholder_alpha));
    }
    text_rect
}

pub(crate) fn outline_with_gap(p: &Painter, rect: Rect, r: f32, gap: Option<(f32, f32)>, stroke: Stroke) {
    let Some((g0, g1)) = gap else {
        p.rect_stroke(rect, r, stroke, StrokeKind::Inside);
        return;
    };
    let rect = rect.shrink(stroke.width / 2.0);
    let arc = |c: Pos2, from: f32| -> Vec<Pos2> {
        (0..=6)
            .map(|s| {
                let a = from + std::f32::consts::FRAC_PI_2 * s as f32 / 6.0;
                c + vec2(a.cos(), a.sin()) * r
            })
            .collect()
    };
    let mut pts = vec![pos2(g1.min(rect.right() - r), rect.top())];
    pts.extend(arc(
        pos2(rect.right() - r, rect.top() + r),
        -std::f32::consts::FRAC_PI_2,
    ));
    pts.extend(arc(pos2(rect.right() - r, rect.bottom() - r), 0.0));
    pts.extend(arc(
        pos2(rect.left() + r, rect.bottom() - r),
        std::f32::consts::FRAC_PI_2,
    ));
    pts.extend(arc(pos2(rect.left() + r, rect.top() + r), std::f32::consts::PI));
    pts.push(pos2(g0.max(rect.left() + r), rect.top()));
    p.add(Shape::line(pts, stroke));
}

#[cfg(test)]
mod tests {
    use super::{Elide, elided_galley};
    use crate::spec::TypeScale;

    #[test]
    fn elision_keeps_the_chosen_part_within_the_width() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui.painter();
            let fit = |text, e| elided_galley(p, text, TypeScale::BodyLarge, egui::Color32::WHITE, 160.0, e);
            let path = "/home/user/projects/screenshots/final-render.png";
            let (start, middle) = (fit(path, Elide::Start), fit(path, Elide::Middle));
            assert!(start.size().x <= 160.0 && middle.size().x <= 160.0);
            assert!(
                start.text().starts_with('\u{2026}') && start.text().ends_with("render.png"),
                "{}",
                start.text()
            );
            assert!(
                middle.text().starts_with("/home") && middle.text().ends_with("r.png"),
                "{}",
                middle.text()
            );
            assert_eq!(fit("a.png", Elide::Start).text(), "a.png");
        });
        out.textures_delta.clear();
    }
}
