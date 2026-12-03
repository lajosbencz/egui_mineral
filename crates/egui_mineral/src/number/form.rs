use super::{NumberChrome, NumberField};
use crate::{
    form::{FieldCtx, FieldInput, Interaction, LabelSlot, kind},
    range::Numeric,
    widget::MineralUi,
};

// A step or committed text commits the field; mixed shows blank with a "Mixed" placeholder. Typed text buffers
// with the spec's `commit_on_submit` or the kit's default.
fn number<K: NumberChrome, N: Numeric + FieldInput>(
    ui: &mut MineralUi<'_, K>,
    f: &mut FieldCtx<'_, N, kind::Number>,
) -> egui::Response {
    let d = Dress::of::<K, N, N>(ui, f);
    let (mixed, current) = (f.mixed(), *f.value());
    f.edit(
        move || current,
        |n| {
            if mixed {
                let mut blank = None;
                let r = d.show(ui, |salt, label, range| {
                    NumberField::optional(salt, label, range, &mut blank)
                });
                if let Some(v) = blank {
                    *n = v;
                }
                r
            } else {
                d.show(ui, |salt, label, range| NumberField::new(salt, label, range, n))
            }
        },
    )
}

// Clearing the text binds `None`.
fn optional_number<K: NumberChrome, N: Numeric + FieldInput<Kind = kind::Number>>(
    ui: &mut MineralUi<'_, K>,
    f: &mut FieldCtx<'_, Option<N>, kind::Number>,
) -> egui::Response {
    let d = Dress::of::<K, N, Option<N>>(ui, f);
    f.edit(
        || None,
        |n| d.show(ui, |salt, label, range| NumberField::optional(salt, label, range, n)),
    )
}

macro_rules! number_widgets {
    ($($t:ty),*) => {$(
        impl<K: NumberChrome> crate::form::FieldWidget<kind::Number, $t> for K {
            type Props = ();

            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, $t, kind::Number>, (): &()) -> egui::Response {
                number(ui, f)
            }
        }

        impl<K: NumberChrome> crate::form::FieldWidget<kind::Number, Option<$t>> for K {
            type Props = ();

            fn show(
                ui: &mut MineralUi<'_, Self>,
                f: &mut FieldCtx<'_, Option<$t>, kind::Number>,
                (): &(),
            ) -> egui::Response {
                optional_number(ui, f)
            }
        }
    )*};
}

// Generic impls over `N` and `Option<N>` would overlap.
number_widgets!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

// Field options and decoration read before the edit borrows the value.
struct Dress<'a> {
    salt: crate::semantic::KeyedSalt,
    label: &'a str,
    range: crate::range::RangeModel,
    visible: bool,
    required: bool,
    disabled: bool,
    commit: bool,
    error: Option<String>,
    supporting: Option<&'a str>,
    placeholder: Option<String>,
    suffix: Option<String>,
    scrub: Option<crate::range::ScrubRate>,
}

impl<'a> Dress<'a> {
    fn of<K: NumberChrome, N: Numeric + FieldInput, V: FieldInput>(
        ui: &MineralUi<'_, K>,
        f: &FieldCtx<'a, V, kind::Number>,
    ) -> Self
    where
        kind::Number: crate::form::FieldKind<V, Options = crate::form::NumberOptions>,
    {
        let (spec, i18n) = (f.spec(), ui.i18n());
        let o = spec.options();
        Self {
            salt: f.salt(),
            label: f.label(),
            range: o.range_for::<N>(),
            visible: f.label_slot() != LabelSlot::External,
            required: f.required(),
            disabled: f.disabled(),
            commit: spec.commits_on_submit() || K::COMMIT_ON_SUBMIT,
            error: f.visible_error().map(|e| e.message(i18n)),
            supporting: f.supporting(),
            placeholder: f.mixed_hint(i18n),
            suffix: o.suffix.as_ref().map(|s| s.text(i18n)),
            scrub: o.scrub,
        }
    }

    fn show<'v, K: NumberChrome, N: Numeric>(
        self,
        ui: &mut MineralUi<'_, K>,
        field: impl FnOnce(crate::semantic::KeyedSalt, &'a str, crate::range::RangeModel) -> NumberField<'v, K, N>,
    ) -> (egui::Response, Interaction) {
        let mut nf = field(self.salt, self.label, self.range)
            .label_visible(self.visible)
            .required(self.required)
            .disabled(self.disabled)
            .commit_on_submit(self.commit)
            .maybe_error(self.error);
        if let Some(h) = self.supporting {
            nf = nf.supporting(h);
        }
        if let Some(p) = self.placeholder {
            nf = nf.placeholder(p);
        }
        if let Some(s) = self.suffix {
            nf = nf.suffix(s);
        }
        if let Some(rate) = self.scrub {
            nf = nf.scrub(rate);
        }
        let r = ui.mineral(nf);
        let edit = Interaction::commit().pending(r.output().pending).blur(r.lost_focus());
        (r.into_response(), edit)
    }
}
