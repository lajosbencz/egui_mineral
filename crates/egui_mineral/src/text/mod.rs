//! Kit-neutral text field. The core owns the bound value, the edit session, masking and its reveal toggle,
//! affixes, placeholder, the trailing button, the character counter, semantics and the form wiring of
//! [`kind::Text`](crate::form::kind::Text); a stylekit paints it through [`TextChrome`].
//!
//! Code generic over the kit names `TextField<'_, K>` with `K: TextChrome`; kits export it under their own
//! name with their [`TextChrome::TextStyle`] setters in an extension trait.

// Setters over `self.style` and `self.dress` shared by the fields built on `TextField`: `()` the chrome, `(value)` the
// value text.
macro_rules! dress_setters {
    () => {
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
        pub fn dress(mut self, dress: $crate::text::TextDress) -> Self {
            self.dress = dress;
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
        pub fn icon(mut self, icon: impl Into<$crate::icon::Icon>) -> Self {
            self.dress.icon = Some(icon.into());
            self
        }

        /// Non-interactive trailing icon, e.g. a unit or status glyph; a trailing button or the reveal toggle takes
        /// the slot instead.
        pub fn trailing_decoration(mut self, icon: impl Into<$crate::icon::Icon>) -> Self {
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

        /// Hover text.
        pub fn tooltip(mut self, text: impl Into<String>) -> Self {
            self.dress.tooltip = Some(text.into());
            self
        }
    };
    (value) => {
        /// Hint shown while empty.
        pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
            self.dress.placeholder = Some(placeholder.into());
            self
        }

        /// Reading-order edge the value aligns to, edited and displayed; default [`Edge::Start`](crate::layout::Edge::Start).
        pub fn text_align(mut self, text_align: $crate::layout::Edge) -> Self {
            self.dress.text_align = Some(text_align);
            self
        }

        /// Digits of the unfocused single-line value keep one width; default `false`.
        pub fn tabular_figures(mut self, tabular_figures: bool) -> Self {
            self.dress.tabular_figures = tabular_figures;
            self
        }

        /// Overflowing text keeps this part visible: a single-line value while unfocused, and the supporting text.
        /// [`Elide::Start`](crate::layout::Elide::Start) shows a path's file name. Default: the value scrolls to its start and the supporting
        /// text follows the kit: Material elides its end, Fluent wraps.
        pub fn elide(mut self, elide: $crate::layout::Elide) -> Self {
            self.dress.elide = Some(elide);
            self
        }
    };
}
pub(crate) use dress_setters;

mod field;
mod form;

use egui::{Align, Color32, Id, Pos2, Rect, Response, TextFormat, Vec2, epaint::MarginF32};

use crate::{icon::Icon, layout::Elide, runtime::Stylekit, widget::MineralUi};

pub(crate) use field::{Shell, line, line_top, with_color};
pub use field::{TextDress, TextField, TextFieldOutput};
pub use form::TextProps;

/// Character counter of `count` characters out of `max`, e.g. `3/10`, in the locale's number format.
pub fn counter(i18n: &crate::i18n::I18n, count: usize, max: usize) -> String {
    let f = i18n.format();
    i18n.tr(crate::i18n::msg::TextCounter {
        count: f.count(count).into(),
        max: f.count(max).into(),
    })
}

/// Painting and geometry of a stylekit's [`TextField`]. Fns take the field's [`TextLook`], fixed for the pass.
pub trait TextChrome: Stylekit + Sized {
    /// Kit look options, e.g. a variant and a size; set with [`TextField::style`].
    type TextStyle: Clone + std::fmt::Debug + Default + Send + Sync + 'static;

    /// Geometry of a field shown with `look`.
    fn text_metrics(ui: &MineralUi<'_, Self>, look: &TextLook<'_, Self>) -> TextMetrics;

    /// Paints the container of `field`, the label and the leading icon; colors and fades of the rest.
    fn text_frame(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, live: TextLive) -> TextPaint;

    /// Icon button centered at `center` for the trailing slot: a [`TextField::trailing_icon`] or the reveal
    /// toggle.
    fn text_button(
        ui: &mut MineralUi<'_, Self>,
        center: Pos2,
        id: Id,
        icon: Icon,
        look: &TextLook<'_, Self>,
        paint: &TextPaint,
    ) -> Response;

    /// Non-interactive icon centered at `center` in the trailing slot ([`TextField::trailing_decoration`]).
    fn text_icon(ui: &mut MineralUi<'_, Self>, center: Pos2, icon: Icon, look: &TextLook<'_, Self>, paint: &TextPaint);

    /// Icon of the reveal toggle of a masked field: it unmasks while `revealed` is `false`.
    fn reveal_icon(ui: &MineralUi<'_, Self>, revealed: bool) -> Icon;

    /// Support row ([`TextLook::support`], `Some`) in the bottom [`TextMetrics::margin`] of `field`.
    fn text_support(ui: &mut MineralUi<'_, Self>, field: Rect, look: &TextLook<'_, Self>, paint: &TextPaint);

    /// Paints the field's text `parts` besides the editor: affixes, placeholder, the elided or tabular copy of
    /// an unfocused value and date segments, each `galley` at `pos` in `color` over its `fill`; usually
    /// [`kit::paint::text_parts`](crate::kit::paint::text_parts) on the kit's painter.
    fn text_parts(ui: &mut MineralUi<'_, Self>, parts: &[TextPart]);

    /// Tooltip of [`TextField::tooltip`] over `response`; default egui's hover text.
    fn text_tooltip(_ui: &MineralUi<'_, Self>, response: &Response, tip: &str) {
        response.clone().on_hover_text(tip);
    }
}

/// What a [`TextChrome`] draws for one field in one pass.
#[derive(Debug)]
#[non_exhaustive]
pub struct TextLook<'s, K: TextChrome> {
    /// Base id of the field, for the kit's animations.
    pub id: Id,
    /// Agent key of the field; parts the kit reports go under it.
    pub key: crate::semantic::StableId,
    /// Kit look options.
    pub style: &'s K::TextStyle,
    /// Visible label; empty when hidden.
    pub label: &'s str,
    /// Marks the label as required.
    pub required: bool,
    /// Leading icon.
    pub leading: Option<Icon>,
    /// End slot taken by a button or a decoration.
    pub trailing: bool,
    /// Visible lines.
    pub lines: usize,
    /// Wraps and grows past one line, also while [`Self::lines`] is 1.
    pub multiline: bool,
    /// Container width; infinite while measuring without a width bound.
    pub width: f32,
    /// Support row below the container.
    pub support: Option<TextSupport<'s>>,
    /// Error state.
    pub invalid: bool,
    /// Disabled state.
    pub disabled: bool,
    /// Special geometry the kit may give the field.
    pub purpose: TextPurpose,
}

/// What a [`TextField`] is for, when a kit lays it out differently ([`TextLook::purpose`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextPurpose {
    /// Plain text entry.
    #[default]
    Plain,
    /// Search input ([`TextField::search`]), e.g. a search box's paddings and dismiss icon.
    Search,
    /// Number field with step buttons inside the container's end, per [`StepLayout::Inside`]; the kit keeps
    /// their room out of [`TextMetrics::text`].
    ///
    /// [`StepLayout::Inside`]: crate::number::StepLayout::Inside
    Steps,
}

/// Pointer and content state of a field in [`TextChrome::text_frame`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextLive {
    /// Editor focus.
    pub focused: bool,
    /// Shown text non-empty.
    pub filled: bool,
    /// Pointer over the container; `false` while disabled.
    pub hovered: bool,
    /// Primary button held over the container.
    pub pressed: bool,
}

/// Geometry of a field from [`TextChrome::text_metrics`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TextMetrics {
    /// Container size at [`TextLook::lines`]; the width is the default width.
    pub size: Vec2,
    /// `true`: the container takes the full finite width offered, [`Self::size`] only when unconstrained.
    /// `false`: the metrics don't depend on [`TextLook::width`].
    pub fill_width: bool,
    /// Room outside the container, e.g. a label above it or the support row below.
    pub margin: MarginF32,
    /// Editor rect inset from the container; `left` is the reading start, `right` the end.
    pub text: MarginF32,
    /// Vertical alignment of single-line text, placeholder and affixes in the editor rect.
    pub v_align: Align,
    /// Value text; its color is replaced by [`TextPaint::input`].
    pub format: TextFormat,
    /// Space between an affix and the value.
    pub affix_gap: f32,
    /// Trailing slot center from the container's end edge.
    pub trailing: f32,
    /// Trailing slot center from the container's top; `None` the container's middle.
    pub trailing_y: Option<f32>,
}

impl TextMetrics {
    /// `size` wide and tall, value text in `format`; no margins or insets.
    pub fn new(size: Vec2, format: TextFormat) -> Self {
        Self {
            size,
            fill_width: false,
            margin: MarginF32::ZERO,
            text: MarginF32::ZERO,
            v_align: Align::Min,
            format,
            affix_gap: 0.0,
            trailing: size.y / 2.0,
            trailing_y: None,
        }
    }
}

/// Colors and fades of a field from [`TextChrome::text_frame`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextPaint {
    /// Value text.
    pub input: Color32,
    /// Placeholder text.
    pub placeholder: Color32,
    /// Prefix and suffix.
    pub affix: Color32,
    /// Trailing button icon.
    pub trailing: Color32,
    /// Text cursor.
    pub caret: Color32,
    /// Selection background.
    pub selection: Color32,
    /// Support row text.
    pub support: Color32,
    /// Placeholder opacity, 0 to 1.
    pub placeholder_alpha: f32,
    /// Affix opacity, 0 to 1.
    pub affix_alpha: f32,
}

impl TextPaint {
    /// Every text color `input`, fully opaque.
    pub const fn new(input: Color32, selection: Color32) -> Self {
        Self {
            input,
            placeholder: input,
            affix: input,
            trailing: input,
            caret: input,
            selection,
            support: input,
            placeholder_alpha: 1.0,
            affix_alpha: 1.0,
        }
    }
}

/// Laid-out text of a field for [`TextChrome::text_parts`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct TextPart {
    /// Top left corner on screen.
    pub pos: Pos2,
    /// Laid-out text.
    pub galley: std::sync::Arc<egui::Galley>,
    /// Color of its placeholder-colored sections.
    pub color: Color32,
    /// Background behind the galley, e.g. [`TextPaint::selection`] under a selected date segment.
    pub fill: Option<Color32>,
}

impl TextPart {
    pub(crate) const fn new(pos: Pos2, galley: std::sync::Arc<egui::Galley>, color: Color32) -> Self {
        Self {
            pos,
            galley,
            color,
            fill: None,
        }
    }
}

/// Content of a support row ([`TextChrome::text_support`]).
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct TextSupport<'s> {
    /// Error message, else supporting text.
    pub text: Option<&'s str>,
    /// `text` is the error message.
    pub error: bool,
    /// Character counter, e.g. `3/10`.
    pub counter: Option<&'s str>,
    /// Overflow of `text`; `None` the kit's own.
    pub elide: Option<Elide>,
}
