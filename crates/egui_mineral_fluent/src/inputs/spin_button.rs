use egui::{CornerRadius, Response, Sense};
use egui_mineral::{
    i18n::Direction,
    kit::paint::VisualState,
    number::{NumberChrome, StepButton, StepLayout},
    range::Numeric,
    widget::{Availability, Interaction, MineralUi},
};

use super::text_field::{TextFieldExt, TextFieldStyle, spin_size};
use super::textbox::InputAppearance;
use crate::spec::ColorToken::{
    ColorNeutralBackground1Hover, ColorNeutralBackground1Pressed, ColorNeutralBackground3Hover,
    ColorNeutralBackground3Pressed, ColorNeutralForeground3, ColorNeutralForeground3Hover,
    ColorNeutralForeground3Pressed, ColorNeutralForegroundDisabled, ColorSubtleBackgroundHover,
    ColorSubtleBackgroundPressed,
};
use crate::{
    Fluent, FluentExt as _, Icon, Size,
    spec::{defaults::spin_button as sp, tokens::geometry as g},
    widget::{
        paint,
        state::{Pick as _, Ramp},
    },
};

/// Fluent `SpinButton`: a number field over any [`Numeric`] with the step buttons stacked in its end, the `Field`
/// label above it and its hint or error below. Typed text commits on Enter or blur by default
/// ([`commit_on_submit`](egui_mineral::number::NumberField::commit_on_submit)); keys, buttons and the wheel over
/// the focused field step.
pub type SpinButton<'a, N = f64> = egui_mineral::number::NumberField<'a, Fluent, N>;

impl NumberChrome for Fluent {
    const COMMIT_ON_SUBMIT: bool = true;

    fn step_layout(_: &MineralUi<'_, Self>, style: &TextFieldStyle) -> StepLayout {
        StepLayout::Inside {
            width: sp::BUTTON_WIDTH,
            height: match spin_size(style.size) {
                Size::Small => sp::BUTTON_HEIGHT_SMALL,
                _ => sp::BUTTON_HEIGHT,
            },
        }
    }

    // Not focusable, no node: the field is the Tab stop and AccessKit node with increment and decrement actions.
    fn step_button(ui: &mut MineralUi<'_, Self>, b: StepButton<'_, Self>) -> Response {
        let t = ui.tokens();
        let id = ui.make_persistent_id(b.salt.id_salt());
        let sense = if b.disabled {
            Sense::hover()
        } else {
            Sense::click() - Sense::FOCUSABLE
        };
        let r = ui.interact(b.rect, id, sense);
        let s = VisualState::of(Interaction::of(&r, Availability::disabled_if(b.disabled)));
        let (fore, fill) = button_ramps(b.style.appearance);
        let dir = ui.i18n().direction();
        ui.painter().rect_filled(b.rect, corner(b.up, dir), fill.pick(s, &t));
        let icon: Icon = if b.up {
            ui.icons().chevron_up
        } else {
            ui.icons().chevron_down
        };
        let glyph = match spin_size(b.style.size) {
            Size::Small => sp::GLYPH_SMALL,
            _ => sp::GLYPH,
        };
        paint::icon(ui.painter(), b.rect.center(), icon, false, glyph, fore.pick(s, &t));
        r
    }
}

impl<N: Numeric> TextFieldExt for SpinButton<'_, N> {
    fn appearance(mut self, appearance: InputAppearance) -> Self {
        self.style_mut().appearance = appearance;
        self
    }

    /// [`Size::Small`] or [`Size::Medium`] (default); [`Size::Large`] is medium, as in React.
    fn size(mut self, size: Size) -> Self {
        self.style_mut().size = size;
        self
    }
}

// useBaseButtonClassName / useButtonStyles `:enabled` colors per appearance.
fn button_ramps(appearance: InputAppearance) -> (Ramp, Ramp) {
    let fore = Ramp::some(
        ColorNeutralForeground3,
        ColorNeutralForeground3Hover,
        ColorNeutralForeground3Pressed,
        ColorNeutralForegroundDisabled,
    );
    let (hover, pressed) = match appearance {
        InputAppearance::Outline | InputAppearance::Underline => {
            (ColorSubtleBackgroundHover, ColorSubtleBackgroundPressed)
        }
        InputAppearance::FilledDarker => (ColorNeutralBackground3Hover, ColorNeutralBackground3Pressed),
        InputAppearance::FilledLighter => (ColorNeutralBackground1Hover, ColorNeutralBackground1Pressed),
    };
    let fill = Ramp {
        rest: None,
        hover: Some(hover),
        pressed: Some(pressed),
        disabled: None,
    };
    (fore, fill)
}

// useButtonStyles.increment `borderTopRightRadius`, decrement `borderBottomRightRadius`: the outer corners.
fn corner(up: bool, dir: Direction) -> CornerRadius {
    let r = CornerRadius::from(g::BORDER_RADIUS_MEDIUM).nw;
    let (nw, ne, sw, se) = match (up, dir) {
        (true, Direction::Ltr) => (0, r, 0, 0),
        (false, Direction::Ltr) => (0, 0, 0, r),
        (true, Direction::Rtl) => (r, 0, 0, 0),
        (false, Direction::Rtl) => (0, 0, r, 0),
    };
    CornerRadius { nw, ne, sw, se }
}
