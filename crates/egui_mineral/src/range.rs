// docs/rules.md rule 10: indices here outlive the frame.
#![deny(clippy::indexing_slicing)]
#![warn(clippy::arithmetic_side_effects)]

use egui::{
    Id, Key, Rangef,
    accesskit::{Action, ActionData},
};

pub use egui_mineral_model::range::*;

use crate::{i18n::Direction, layout::Axis};

/// Screen orientation of a value track; maps positions and arrow keys to value direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    axis: Axis,
    reversed: bool,
}

impl Track {
    /// Min at the leading edge: left in LTR, right in RTL.
    pub fn horizontal(dir: Direction) -> Self {
        Self {
            axis: Axis::Horizontal,
            reversed: dir == Direction::Rtl,
        }
    }

    /// Max at the top.
    pub fn vertical() -> Self {
        Self {
            axis: Axis::Vertical,
            reversed: true,
        }
    }

    /// Unmirrored: min at the left, regardless of text direction.
    pub fn horizontal_ltr() -> Self {
        Self::horizontal(Direction::Ltr)
    }

    /// Max at the bottom.
    pub fn vertical_down() -> Self {
        Self::vertical().reversed()
    }

    /// Swaps the ends.
    #[must_use]
    pub fn reversed(mut self) -> Self {
        self.reversed = !self.reversed;
        self
    }

    /// Screen axis the value runs along.
    pub fn axis(self) -> Axis {
        self.axis
    }

    /// Max sits at the left/top end.
    pub fn max_at_start(self) -> bool {
        self.reversed
    }

    /// `1.0` when the value grows along the screen axis (right or down), else `-1.0`.
    pub fn sign(self) -> f32 {
        if self.reversed { -1.0 } else { 1.0 }
    }

    fn key_sign(self, key: Key) -> Option<i64> {
        let (forward, back, up, down) = match self.axis {
            Axis::Horizontal => (Key::ArrowRight, Key::ArrowLeft, Key::ArrowUp, Key::ArrowDown),
            Axis::Vertical => (Key::ArrowDown, Key::ArrowUp, Key::ArrowRight, Key::ArrowLeft),
        };
        let (along, against) = if self.reversed { (-1, 1) } else { (1, -1) };
        match key {
            k if k == forward => Some(along),
            k if k == back => Some(against),
            k if k == up => Some(1),
            k if k == down => Some(-1),
            _ => None,
        }
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::RangeModel {}
}

/// Track mapping, keys and AccessKit requests of a [`RangeModel`]; sealed, implemented for it only.
pub trait RangeModelExt: sealed::Sealed {
    /// Value under screen coordinate `pos` of `span` (the track extent along its axis).
    fn value_at(&self, span: Rangef, pos: f32, track: Track) -> f64;

    /// Screen coordinate of `v` within `span`; inverse of [`Self::value_at`].
    fn position_of(&self, span: Rangef, v: f64, track: Track) -> f32;

    /// Value after `key`: arrows step ([`RangeModel::step_by`]); PageUp/PageDown move `jump` (else 10%
    /// of the span) on [`Scale::Linear`], 10% of the track on [`Scale::Log`].
    fn on_key(&self, v: f64, key: Key, track: Track) -> Option<f64>;

    /// `v` after this pass's keys (while `id` has focus; arrows stay with it) and AccessKit requests on `id`.
    fn drive(&self, core: &crate::runtime::Core, id: Id, v: f64, track: Track) -> f64;

    /// Value requested by this pass's AccessKit `SetValue`/`Increment`/`Decrement` requests on `id`; `None`
    /// without any.
    fn accesskit(&self, core: &crate::runtime::Core, id: Id, v: f64) -> Option<f64>;
}

impl RangeModelExt for RangeModel {
    fn value_at(&self, span: Rangef, pos: f32, track: Track) -> f64 {
        let f = f64::from(if span.span() <= 0.0 {
            0.0
        } else {
            (pos - span.min) / span.span()
        });
        self.from_fraction(if track.reversed { 1.0 - f } else { f })
    }

    fn position_of(&self, span: Rangef, v: f64, track: Track) -> f32 {
        let f = self.fraction(v) as f32;
        egui::lerp(span, if track.reversed { 1.0 - f } else { f })
    }

    fn on_key(&self, v: f64, key: Key, track: Track) -> Option<f64> {
        Some(match key {
            Key::PageUp => self.page_by(v, 1),
            Key::PageDown => self.page_by(v, -1),
            Key::Home => self.snap(self.min()),
            Key::End => self.snap(self.max()),
            _ => self.step_by(v, track.key_sign(key)?),
        })
    }

    fn drive(&self, core: &crate::runtime::Core, id: Id, v: f64, track: Track) -> f64 {
        let ctx = core.ctx();
        let mut v = v;
        if ctx.memory(|m| m.has_focus(id)) {
            crate::kit::interact::lock_arrows(ctx, id, crate::kit::interact::Arrows::Both);
            for k in crate::kit::interact::plain_key_presses(ctx) {
                v = self.on_key(v, k, track).unwrap_or(v);
            }
        }
        self.accesskit(core, id, v).unwrap_or(v)
    }

    fn accesskit(&self, core: &crate::runtime::Core, id: Id, v: f64) -> Option<f64> {
        let ctx = core.ctx();
        // Fetched outside `ctx.input`: never take the I18n lock under the ctx lock.
        let locale = core.i18n().format();
        ctx.input(|i| {
            let mut out = None;
            for r in i.accesskit_action_requests(id, Action::SetValue) {
                out = match &r.data {
                    Some(ActionData::NumericValue(n)) if n.is_finite() => Some(self.snap(*n)),
                    Some(ActionData::NumericValue(_)) => {
                        crate::kit::sanitize::report(format_args!("SetValue on {id:?}: non-finite number"));
                        out
                    }
                    Some(ActionData::Value(s)) => {
                        let parsed = self.parse(s, locale.as_ref());
                        if parsed.is_none() {
                            crate::kit::sanitize::report(format_args!(
                                "SetValue on {id:?}: not a number ({} chars)",
                                s.chars().count()
                            ));
                        }
                        parsed.or(out)
                    }
                    _ => out,
                };
            }
            let inc = i.num_accesskit_action_requests(id, Action::Increment);
            let dec = i.num_accesskit_action_requests(id, Action::Decrement);
            if inc > 0 || dec > 0 {
                let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
                out = Some(self.step_by(out.unwrap_or(v), count(inc).saturating_sub(count(dec))));
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn significant_digits_grid_log_steps_and_keep_bounds_exact() {
        let r = RangeModel::new(0.1, 100.0).scale(Scale::Log).significant(3);
        assert_eq!(r.step_by(1.2, 1), 1.29, "1% of the track lands on 3 digits");
        assert_eq!(r.step_by(1.29, 1), 1.38, "the next step starts from the rounded value");
        for v in [0.123_456, 1.2, 2.749_041_183_321_324, 99.95, 12.345] {
            assert_eq!(r.snap(r.snap(v)), r.snap(v), "snap is idempotent at {v}");
        }
        assert_eq!(r.snap(2.749_041_183_321_324), 2.75);
        let wide = RangeModel::new(1.0, 20_001.0).significant(3);
        assert_eq!(
            wide.on_key(5.0, Key::End, Track::vertical()),
            Some(20_001.0),
            "max stays reachable"
        );
        assert_eq!(wide.snap(19_999.0), 20_000.0);
    }

    #[test]
    fn snap_keys_and_track_mapping() {
        let r = RangeModel::new(0.0, 10.0).step(2.5);
        let (ltr, rtl) = (Track::horizontal(Direction::Ltr), Track::horizontal(Direction::Rtl));
        assert!((r.snap(3.9) - 5.0).abs() < 1e-9);
        assert_eq!(r.on_key(5.0, Key::ArrowLeft, rtl), Some(7.5));
        assert_eq!(r.on_key(5.0, Key::ArrowUp, rtl), Some(7.5));
        assert_eq!(r.on_key(5.0, Key::End, ltr), Some(10.0));
        let span = Rangef::new(100.0, 200.0);
        assert!((r.value_at(span, 150.0, ltr) - 5.0).abs() < 1e-9);
        assert!((r.position_of(span, 10.0, rtl) - 100.0).abs() < 1e-4);
        assert_eq!(r.ticks(10).len(), 5);
        assert_eq!(r.parse(" 6.1 ", &crate::test_support::en_us()), Some(6.1));
        assert_eq!(r.parse("12", &crate::test_support::en_us()), Some(10.0));
    }

    #[test]
    fn vertical_track_keys_and_positions() {
        let r = RangeModel::new(0.0, 10.0).step(1.0);
        let top = Track::vertical();
        let down = Track::vertical_down();
        assert_eq!(down, top.reversed());
        let span = Rangef::new(0.0, 100.0);
        assert!(top.max_at_start() && !down.max_at_start());
        assert!((r.position_of(span, 10.0, top) - 0.0).abs() < 1e-4);
        assert!((r.value_at(span, 100.0, top)).abs() < 1e-9);
        assert!((r.value_at(span, 100.0, down) - 10.0).abs() < 1e-9);
        assert_eq!(r.on_key(5.0, Key::ArrowUp, top), Some(6.0));
        assert_eq!(r.on_key(5.0, Key::ArrowDown, top), Some(4.0));
        assert_eq!(r.on_key(5.0, Key::ArrowRight, top), Some(6.0));
        assert_eq!(r.on_key(5.0, Key::ArrowLeft, top), Some(4.0));
        assert_eq!(r.on_key(5.0, Key::ArrowDown, down), Some(6.0));
        assert_eq!(r.on_key(5.0, Key::ArrowUp, down), Some(4.0));
        assert_eq!(r.on_key(5.0, Key::Enter, top), None);
    }

    #[test]
    fn accesskit_ignores_non_finite_numbers() {
        let ctx = crate::test_support::ctx();
        let rt = crate::test_support::runtime(&ctx);
        let id = Id::unique("r");
        let set = egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: Action::SetValue,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: id.accesskit_id(),
            data: Some(ActionData::NumericValue(f64::NAN)),
        });
        let mut got = Some(0.0);
        crate::test_support::run(&ctx, crate::test_support::input(vec![set]), |_| {
            got = RangeModel::new(0.0, 10.0).accesskit(rt.core(), id, 5.0);
        });
        assert_eq!(got, None);
    }

    #[test]
    fn log_scale_maps_ratios_and_steps_by_track_share() {
        let ltr = Track::horizontal_ltr();
        let r = RangeModel::new(20.0, 20_000.0).scale(Scale::Log);
        assert!((r.fraction(200.0) - 1.0 / 3.0).abs() < 1e-12, "a decade is a third");
        for v in [20.0, 63.0, 1000.0, 20_000.0] {
            assert!((r.from_fraction(r.fraction(v)) - v).abs() < 1e-9 * v, "round trip {v}");
        }
        assert!(
            (r.value_at(Rangef::new(0.0, 300.0), 100.0, ltr) - 200.0).abs() < 1e-3,
            "f32 screen space"
        );
        assert!((r.step_by(1000.0, 1) - 1000.0 * 1000f64.powf(0.01)).abs() < 1e-9);
        let page = r.on_key(1000.0, Key::PageDown, ltr).unwrap();
        assert!((page - 1000.0 / 1000f64.powf(0.1)).abs() < 1e-9);

        let grid = RangeModel::new(1.0, 10.0).step(1.0).scale(Scale::Log);
        assert_eq!(grid.step_by(5.0, 1), 6.0, "a share below the grid moves one step");
        assert_eq!(grid.step_by(5.0, -1), 4.0);
        assert_eq!(grid.step_by(10.0, 1), 10.0);
        assert_eq!(grid.step_by(5.0, 0), 5.0);

        let ratio = r.ratio(2.0);
        assert!(
            (ratio.step_by(1000.0, 1) - 2000.0).abs() < 1e-9,
            "arrows multiply by the ratio"
        );
        let wide = RangeModel::new(1.0, 1e7).scale(Scale::Log).ratio(2.0);
        let page = wide.on_key(4096.0, Key::PageDown, ltr).unwrap();
        assert!((page - 4.0).abs() < 1e-9, "pages by ratio^10");
        assert_eq!(r.ratio(1.0), r, "a ratio of 1 is ignored");
        assert_eq!(
            RangeModel::new(5.0, 5.0).scale(Scale::Log).ratio(2.0).step_by(5.0, 0),
            5.0
        );
    }

    #[test]
    fn log_pages_honor_jump_and_stalled_steps_add_up() {
        let r = RangeModel::new(1.0, 1000.0)
            .scale(Scale::Log)
            .ratio(1.02)
            .step(1.0)
            .jump(10.0);
        assert_eq!(r.on_key(10.0, Key::PageUp, Track::vertical()), Some(20.0));
        assert_eq!(r.on_key(20.0, Key::PageDown, Track::vertical()), Some(10.0));
        let no_jump = RangeModel::new(1.0, 1000.0).scale(Scale::Log).ratio(1.02).step(1.0);
        assert_eq!(
            no_jump.on_key(10.0, Key::PageUp, Track::vertical()),
            Some(12.0),
            "ratio page only"
        );
        for n in 1..=5 {
            assert_eq!(no_jump.step_by(10.0, n), 10.0 + n as f64, "{n} stalled steps");
            assert_eq!(no_jump.step_by(10.0, -n), 10.0 - n as f64);
        }
        let sig = RangeModel::new(0.1, 100.0)
            .scale(Scale::Log)
            .ratio(1.001)
            .significant(2);
        assert_eq!(sig.step_by(1.0, 3), 1.3, "stalled significant steps repeat");
    }
}
