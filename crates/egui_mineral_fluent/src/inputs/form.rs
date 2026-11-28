use egui::emath::Numeric;
use egui_mineral::date::Date;
use egui_mineral::form::{
    FieldCtx, FieldInput, FieldKind, FieldWidget, Form, FormFields, FormFooter, FormModel, FormResponse, FormUi, Label,
    LabelSlot, NumberOptions, kind,
};
use egui_mineral::select::{ItemKey, Selection};
use egui_mineral::semantic::{self, KeyedSalt, Role, SemanticNode, StableId};
use egui_mineral::widget::MineralUi;

use crate::Fluent;
use crate::actions::{ButtonAppearance, PushButton};
use crate::feedback::{MessageBar, MessageBarIntent};
use crate::inputs::{
    Checkbox, DatePicker, Dropdown, Field, FieldContext, Input, Slider, SpinButton, Switch, Textarea, Validation,
};
use crate::msg;

mod sealed {
    pub trait Sealed {}
    impl<T> Sealed for egui_mineral::form::Form<'_, T> {}
}

/// Shows a core [`Form`](struct@Form) with Fluent inputs ([`FieldWidget`] for each core [`kind`]), each control in a [`Field`]
/// carrying its label, hint and error; sealed. The submit is a primary [`PushButton`] after the fields, form errors
/// show in an error [`MessageBar`].
pub trait FormExt<T>: sealed::Sealed {
    /// `add` places the fields.
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        add: impl FnOnce(&mut FormUi<'_, '_, '_, Fluent, T>) -> R,
    ) -> FormResponse<R>;

    /// Every declared field in declaration order.
    fn show_all(self, ui: &mut MineralUi<'_, Fluent>) -> FormResponse<()>
    where
        T: FormFields<Fluent>;
}

impl<T: FormModel> FormExt<T> for Form<'_, T> {
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        add: impl FnOnce(&mut FormUi<'_, '_, '_, Fluent, T>) -> R,
    ) -> FormResponse<R> {
        self.show_with(ui, add, footer)
    }

    fn show_all(self, ui: &mut MineralUi<'_, Fluent>) -> FormResponse<()>
    where
        T: FormFields<Fluent>,
    {
        #[expect(
            clippy::redundant_closure_for_method_calls,
            reason = "the method path is not general over the `FormUi` lifetimes"
        )]
        self.show_with(ui, |f| f.rest(), footer)
    }
}

impl egui_mineral::form::FormKit for Fluent {
    fn section(ui: &mut MineralUi<'_, Self>, key: StableId, title: &str) -> egui::Response {
        heading(ui, key, title)
    }
}

// Every core kind.
impl egui_mineral::form::DynWidgets for Fluent {
    const WIDGETS: egui_mineral::form::DynTable<Self> = egui_mineral::form::DynTable {
        text: Some(FieldWidget::show),
        check: Some(FieldWidget::show),
        switch: Some(FieldWidget::show),
        number: Some(FieldWidget::show),
        slider: Some(FieldWidget::show),
        date: Some(FieldWidget::show),
        pick: Some(FieldWidget::show),
        multi_pick: Some(FieldWidget::show),
    };
}

// Input, or a Textarea past one row; masked is a password input. Enter in an Input submits. Mixed shows blank
// with a "Mixed" placeholder.
impl FieldWidget<kind::Text, String> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, String, kind::Text>) -> egui::Response {
        let spec = f.spec();
        let o = spec.options();
        let label = f.label();
        let single = o.rows == 1;
        let placeholder = placeholder(ui, f, o.placeholder.as_ref());
        let commit = spec.commits_on_submit();
        let r = wrapped(ui, f, true, String::new, |ui, salt, text, cx| {
            if single {
                let mut input = Input::new(salt, label, text)
                    .password(o.masked)
                    .commit_on_submit(commit)
                    .disabled(cx.disabled)
                    .validation(cx.validation);
                if let Some(p) = placeholder {
                    input = input.placeholder(p);
                }
                ui.mineral(input).into_response()
            } else {
                let mut area = Textarea::new(salt, label, text)
                    .rows(u8::try_from(o.rows).unwrap_or(u8::MAX))
                    .commit_on_submit(commit)
                    .disabled(cx.disabled)
                    .validation(cx.validation);
                if let Some(p) = placeholder {
                    area = area.placeholder(p);
                }
                ui.mineral(area).into_response()
            }
        });
        if r.changed() {
            f.changed();
        }
        if r.lost_focus() {
            f.blurred();
            if single && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                f.submit();
            }
        }
        r
    }
}

// In a label column the column carries the label, not the control. Mixed is the `mixed` dash.
impl FieldWidget<kind::Check, bool> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Check>) -> egui::Response {
        let label = f.label();
        let own = f.label_slot() == LabelSlot::Own;
        let mixed = f.mixed();
        let r = wrapped(
            ui,
            f,
            !own,
            || false,
            |ui, salt, checked, cx| {
                ui.mineral(
                    Checkbox::new(salt, label, checked)
                        .mixed(mixed)
                        .disabled(cx.disabled)
                        .label_visible(own),
                )
                .into_response()
            },
        );
        pick(f, &r);
        r
    }
}

// No mixed state: mixed shows off.
impl FieldWidget<kind::Switch, bool> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Switch>) -> egui::Response {
        let label = f.label();
        let own = f.label_slot() == LabelSlot::Own;
        let r = wrapped(
            ui,
            f,
            !own,
            || false,
            |ui, salt, checked, cx| {
                ui.mineral(
                    Switch::new(salt, label, checked)
                        .disabled(cx.disabled)
                        .label_visible(own),
                )
                .into_response()
            },
        );
        pick(f, &r);
        r
    }
}

impl<K: ItemKey> FieldWidget<kind::Pick, Option<K>> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<K>, kind::Pick>) -> egui::Response {
        let label = f.label();
        let items = choices(ui, f.spec().options().items());
        let r = wrapped(
            ui,
            f,
            true,
            || None,
            |ui, salt, picked, cx| {
                ui.mineral(
                    Dropdown::optional(salt, label, picked)
                        .items(items)
                        .disabled(cx.disabled)
                        .validation(cx.validation),
                )
                .into_response()
            },
        );
        pick(f, &r);
        r
    }
}

impl<K: ItemKey> FieldWidget<kind::MultiPick, Selection<K>> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Selection<K>, kind::MultiPick>) -> egui::Response {
        let label = f.label();
        let items = choices(ui, f.spec().options().items());
        let r = wrapped(ui, f, true, Selection::default, |ui, salt, picked, cx| {
            ui.mineral(
                Dropdown::multi(salt, label, picked)
                    .items(items)
                    .disabled(cx.disabled)
                    .validation(cx.validation),
            )
            .into_response()
        });
        pick(f, &r);
        r
    }
}

impl FieldWidget<kind::Date, Option<Date>> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<Date>, kind::Date>) -> egui::Response {
        let label = f.label();
        let r = wrapped(
            ui,
            f,
            true,
            || None,
            |ui, salt, day, cx| {
                ui.mineral(
                    DatePicker::new(salt, label, day)
                        .disabled(cx.disabled)
                        .validation(cx.validation),
                )
                .into_response()
            },
        );
        pick(f, &r);
        r
    }
}

// Mixed shows blank until a pick.
impl FieldWidget<kind::Date, Date> for Fluent {
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Date, kind::Date>) -> egui::Response {
        let label = f.label();
        let (current, mixed) = (*f.value(), f.mixed());
        let r = wrapped(
            ui,
            f,
            true,
            || current,
            |ui, salt, day, cx| {
                let mut value = (!mixed).then_some(*day);
                let r = ui
                    .mineral(
                        DatePicker::new(salt, label, &mut value)
                            .disabled(cx.disabled)
                            .validation(cx.validation),
                    )
                    .into_response();
                if let Some(d) = value {
                    *day = d;
                }
                r
            },
        );
        pick(f, &r);
        r
    }
}

// A step or committed text commits the field; mixed shows blank. Spin buttons always buffer typed text, so
// `commit_on_submit` is moot.
fn number<N: Numeric + FieldInput>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, N, kind::Number>,
) -> egui::Response
where
    kind::Number: FieldKind<N, Options = NumberOptions>,
{
    let label = f.label();
    let o = f.spec().options();
    let range = o.range_for::<N>();
    let suffix = o.suffix.as_ref().map(|s| s.text(ui.i18n()));
    let placeholder = placeholder(ui, f, None);
    let (current, mixed) = (*f.value(), f.mixed());
    let r = wrapped(
        ui,
        f,
        true,
        || current,
        |ui, salt, n, cx| {
            if mixed {
                let mut blank = None;
                let spin = SpinButton::optional(salt, label, range, &mut blank);
                let r = ui.mineral(spin_dress(spin, cx, suffix, placeholder)).into_response();
                if let Some(v) = blank {
                    *n = v;
                }
                r
            } else {
                let spin = SpinButton::new(salt, label, range, n);
                ui.mineral(spin_dress(spin, cx, suffix, placeholder)).into_response()
            }
        },
    );
    pick(f, &r);
    r
}

macro_rules! number_widgets {
    ($($t:ty),*) => {$(
        impl FieldWidget<kind::Number, $t> for Fluent {
            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, $t, kind::Number>) -> egui::Response {
                number(ui, f)
            }
        }

        impl FieldWidget<kind::Number, Option<$t>> for Fluent {
            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<$t>, kind::Number>) -> egui::Response {
                optional_number(ui, f)
            }
        }
    )*};
}

// `SpinButton` per number type, `SpinButton::optional` for `Option`s (clearing binds `None`); generic impls over
// `N` and `Option<N>` would overlap.
number_widgets!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

fn optional_number<N: Numeric>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, Option<N>, kind::Number>,
) -> egui::Response
where
    kind::Number: FieldKind<Option<N>, Options = NumberOptions>,
{
    let label = f.label();
    let o = f.spec().options();
    let range = o.range_for::<N>();
    let suffix = o.suffix.as_ref().map(|s| s.text(ui.i18n()));
    let placeholder = placeholder(ui, f, None);
    let r = wrapped(
        ui,
        f,
        true,
        || None,
        |ui, salt, n, cx| {
            let spin = SpinButton::optional(salt, label, range, n);
            ui.mineral(spin_dress(spin, cx, suffix, placeholder)).into_response()
        },
    );
    pick(f, &r);
    r
}

fn spin_dress<N: Numeric>(
    spin: SpinButton<'_, N>,
    cx: FieldContext,
    suffix: Option<String>,
    placeholder: Option<String>,
) -> SpinButton<'_, N> {
    let mut spin = spin.disabled(cx.disabled).validation(cx.validation);
    if let Some(s) = suffix {
        spin = spin.suffix(s);
    }
    if let Some(p) = placeholder {
        spin = spin.placeholder(p);
    }
    spin
}

// No mixed state: mixed shows the bound value.
impl<N: Numeric + FieldInput> FieldWidget<kind::Slider, N> for Fluent
where
    kind::Slider: FieldKind<N, Options = NumberOptions>,
{
    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, N, kind::Slider>) -> egui::Response {
        let label = f.label();
        let range = f.spec().options().range_for::<N>();
        let current = *f.value();
        let r = wrapped(
            ui,
            f,
            true,
            || current,
            |ui, salt, n, cx| {
                ui.mineral(Slider::new(salt, label, range, n).disabled(cx.disabled))
                    .into_response()
            },
        );
        pick(f, &r);
        r
    }
}

// The "Mixed" hint while mixed, else the field's own.
fn placeholder<V: FieldInput, Kd: FieldKind<V>>(
    ui: &MineralUi<'_, Fluent>,
    f: &FieldCtx<'_, V, Kd>,
    own: Option<&Label>,
) -> Option<String> {
    f.mixed_hint(ui.i18n()).or_else(|| own.map(|p| p.text(ui.i18n())))
}

fn choices<K: Clone>(ui: &MineralUi<'_, Fluent>, items: &[(K, Label)]) -> Vec<(K, String)> {
    items.iter().map(|(k, l)| (k.clone(), l.text(ui.i18n()))).collect()
}

// `control` in a `Field` with the label, hint and error; while mixed it edits `blank()`.
fn wrapped<V: FieldInput, Kd: FieldKind<V>>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, V, Kd>,
    labeled: bool,
    blank: impl FnOnce() -> V,
    control: impl FnOnce(&mut MineralUi<'_, Fluent>, KeyedSalt, &mut V, FieldContext) -> egui::Response,
) -> egui::Response {
    let salt = f.salt();
    let mut field = Field::new(salt.child("field"))
        .required(f.required())
        .disabled(f.disabled());
    if labeled {
        field = field.label(f.label());
    }
    field = field.placed(f.label_slot());
    if let Some(h) = f.supporting() {
        field = field.hint(h);
    }
    if let Some(e) = f.visible_error() {
        field = field.validation(Validation::Error, e.message(ui.i18n()));
    }
    f.with_value(blank, |value| {
        let r = field.show(ui, |ui, cx| control(ui, salt, value, cx)).inner;
        let changed = r.changed();
        (r, changed)
    })
    .0
}

// Fluent Subtitle2, as a form grid section.
pub(crate) fn heading(ui: &mut MineralUi<'_, Fluent>, key: StableId, title: &str) -> egui::Response {
    use crate::{FluentExt as _, spec::ColorToken::ColorNeutralForeground1, typography::TypeRamp};
    let color = ui.tokens().color(ColorNeutralForeground1);
    let mut job = egui::text::LayoutJob::single_section(title.to_owned(), TypeRamp::Subtitle2.format(ui.ctx(), color));
    job.wrap.max_width = ui.available_width();
    let galley = ui.painter().layout_job(job);
    let width = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, galley.size().y), egui::Sense::hover());
    let x = ui
        .i18n()
        .direction()
        .start_x(rect, egui::Rangef::new(0.0, galley.size().x));
    ui.painter().galley(egui::pos2(x, rect.top()), galley, color);
    semantic::emit(ui.ctx(), Some(r.id), r.rect, || {
        SemanticNode::new(key, Role::Heading, title)
    });
    r
}

// A pick commits the field, as a blur does for text.
fn pick<V: FieldInput, Kd: FieldKind<V>>(f: &mut FieldCtx<'_, V, Kd>, r: &egui::Response) {
    if r.changed() {
        f.committed();
    } else if r.lost_focus() {
        f.blurred();
    }
}

fn footer(ui: &mut MineralUi<'_, Fluent>, f: &FormFooter<'_>) -> bool {
    let rt = ui.rt();
    if let Some(e) = f.error {
        let message = e.message(ui.i18n());
        MessageBar::new(f.form_salt.child("error"), message)
            .intent(MessageBarIntent::Error)
            .show(ui);
    }
    if !f.submit {
        return false;
    }
    let label = f
        .submit_label
        .map_or_else(|| crate::tr(rt.i18n(), msg::SUBMIT), str::to_owned);
    ui.mineral(
        PushButton::new(f.form_salt.child("submit"), label)
            .appearance(ButtonAppearance::Primary)
            .disabled(!f.enabled),
    )
    .clicked()
}
