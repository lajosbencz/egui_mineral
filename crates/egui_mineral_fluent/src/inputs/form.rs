use egui_mineral::date::Date;
use egui_mineral::form::{
    Action, FieldCtx, FieldInput, FieldKind, FieldWidget, Form, FormFields, FormModel, FormResponse, FormUi,
    Interaction, Label, LabelSlot, ListAction, ListControl, SubmitControl, kind,
};
use egui_mineral::i18n::DirectionExt as _;
use egui_mineral::range::{Numeric, ScrubRate};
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
    impl<T: egui_mineral::form::FormModel> Sealed for egui_mineral::form::Form<'_, T> {}
}

/// Shows a core [`Form`](struct@Form) with Fluent inputs ([`FieldWidget`] for each core [`kind`]), each control in a [`Field`]
/// carrying its label, hint and error; sealed. The submit is a primary [`PushButton`] after the fields, form errors
/// show in an error [`MessageBar`].
pub trait FormExt<T: FormModel>: sealed::Sealed {
    /// `add` places the fields.
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        add: impl FnOnce(&mut FormUi<'_, '_, Fluent, T>) -> R,
    ) -> FormResponse<T, R>;

    /// Every declared field in declaration order.
    fn show_all(self, ui: &mut MineralUi<'_, Fluent>) -> FormResponse<T>
    where
        T: FormFields<Fluent>;
}

impl<T: FormModel> FormExt<T> for Form<'_, T> {
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        add: impl FnOnce(&mut FormUi<'_, '_, Fluent, T>) -> R,
    ) -> FormResponse<T, R> {
        self.show_with(ui, |f| {
            let r = add(f);
            f.footer();
            r
        })
    }

    fn show_all(self, ui: &mut MineralUi<'_, Fluent>) -> FormResponse<T>
    where
        T: FormFields<Fluent>,
    {
        self.show_with(ui, |f| {
            f.rest();
            f.footer();
        })
    }
}

impl egui_mineral::form::FormKit for Fluent {
    fn section(ui: &mut MineralUi<'_, Self>, key: StableId, title: &str) -> egui::Response {
        heading(ui, key, title)
    }

    // Brand stroke, thick: Fluent has no list drop indicator (docs/divergences.md).
    fn drop_indicator(ui: &mut MineralUi<'_, Self>, span: egui::Rangef, y: f32) {
        use crate::{FluentExt as _, spec::ColorToken::ColorBrandStroke1, spec::tokens::geometry::STROKE_WIDTH_THICK};
        let color = ui.tokens().color(ColorBrandStroke1);
        ui.painter()
            .hline(span, y, egui::Stroke::new(STROKE_WIDTH_THICK, color));
    }

    // Field stack gap, section gap of a form, Field's horizontal label gap.
    fn spacing(ui: &MineralUi<'_, Self>) -> egui_mineral::form::FormSpacing {
        use crate::spec::tokens::geometry as g;
        egui_mineral::form::FormSpacing::from_style(ui.spacing())
            .with_row_gap(g::SPACING_VERTICAL_M)
            .with_section_gap(g::SPACING_VERTICAL_XXL)
            .with_heading_gap(g::SPACING_VERTICAL_M)
            .with_label_gap(crate::inputs::Field::label_gap(ui))
    }

    // Field label: required mark in the danger color.
    fn label(ui: &mut MineralUi<'_, Self>, label: &str, required: bool) -> egui::Response {
        crate::inputs::FieldLabel::new("", label).required(required).paint(ui)
    }

    fn label_size(ui: &MineralUi<'_, Self>, label: &str, required: bool, wrap_width: f32) -> egui::Vec2 {
        crate::inputs::FieldLabel::new("", label)
            .required(required)
            .size_wrapped(ui, wrap_width)
    }

    fn form_error(ui: &mut MineralUi<'_, Self>, form_salt: &KeyedSalt, error: &str) -> egui::Response {
        MessageBar::new(form_salt.child("error"), error)
            .intent(MessageBarIntent::Error)
            .show(ui)
            .response
    }

    // Body1 for text and labels, Caption1 in the secondary foreground for notes.
    fn text(ui: &mut MineralUi<'_, Self>, text: &str, role: egui_mineral::form::TextRole) -> egui::Response {
        let (galley, color) = text_galley(ui, text, role, ui.available_width());
        let (rect, r) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
        ui.painter().galley(rect.min, galley, color);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        r
    }

    fn text_size(
        ui: &MineralUi<'_, Self>,
        text: &str,
        role: egui_mineral::form::TextRole,
        wrap_width: f32,
    ) -> egui::Vec2 {
        text_galley(ui, text, role, wrap_width).0.size()
    }
}

fn text_galley(
    ui: &MineralUi<'_, Fluent>,
    text: &str,
    role: egui_mineral::form::TextRole,
    wrap_width: f32,
) -> (std::sync::Arc<egui::Galley>, egui::Color32) {
    use crate::{
        FluentExt as _,
        spec::ColorToken::{ColorNeutralForeground1, ColorNeutralForeground3},
        typography::TypeRamp,
    };
    let (ramp, token) = match role {
        egui_mineral::form::TextRole::Note => (TypeRamp::Caption1, ColorNeutralForeground3),
        egui_mineral::form::TextRole::Heading => (TypeRamp::Body1Strong, ColorNeutralForeground1),
        _ => (TypeRamp::Body1, ColorNeutralForeground1),
    };
    let color = ui.tokens().color(token);
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), ramp.format(ui.ctx(), color));
    job.wrap.max_width = wrap_width;
    (ui.painter().layout_job(job), color)
}

impl egui_mineral::form::FormKitControls for Fluent {
    fn submit(ui: &mut MineralUi<'_, Self>, c: &SubmitControl<'_>) -> egui::Response {
        let label = c.label.map_or_else(|| crate::tr(ui.i18n(), msg::SUBMIT), str::to_owned);
        ui.mineral(
            PushButton::new(c.form_salt.child("submit"), label)
                .appearance(ButtonAppearance::Primary)
                .disabled(!c.enabled),
        )
        .into_response()
    }

    fn divider(ui: &mut MineralUi<'_, Self>) -> egui::Response {
        let salt = ui.next_auto_id().value();
        ui.mineral(crate::surfaces::Divider::new(("form-divider", salt)))
            .into_response()
    }

    // Subtle buttons: labelled for adding, icon-only for item changes.
    type Glyph = egui_mineral::icon::Icon;

    // Subtle buttons: Add shows its label, the others are icon-only with the label as tooltip by default.
    fn list_control(
        ui: &mut MineralUi<'_, Self>,
        salt: KeyedSalt,
        control: ListControl<'_, Self::Glyph>,
    ) -> egui::Response {
        use crate::icons::{ICON_ADD, ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_DELETE, ICON_RE_ORDER_DOTS_VERTICAL};
        let (icon, visible) = match control.action {
            ListAction::Add => (ICON_ADD, true),
            ListAction::MoveUp => (ICON_ARROW_UP, false),
            ListAction::MoveDown => (ICON_ARROW_DOWN, false),
            ListAction::Drag => (ICON_RE_ORDER_DOTS_VERTICAL, false),
            _ => (ICON_DELETE, false),
        };
        let icon = control.glyph.unwrap_or_else(|| icon.into());
        let r = ui
            .mineral(
                PushButton::new(salt, control.label)
                    .appearance(ButtonAppearance::Subtle)
                    .icon(icon)
                    .label_visible(visible)
                    .disabled(!control.enabled),
            )
            .into_response();
        match (control.tooltip, visible) {
            (Some(t), _) => r.on_hover_text(t),
            (None, false) => r.on_hover_text(control.label),
            (None, true) => r,
        }
    }
}

/// Modal [`Dialog`](crate::surfaces::Dialog) of form content, a form [`Container`](egui_mineral::form::Container) shown with
/// [`FormUi::within`]: the content goes in a [`Column`](egui_mineral::form::Column), place the submit control in
/// it. A dismissal clears `open`; the app clears it on [`FormResponse::submitted`] or a cancel.
#[derive(Debug)]
#[must_use = "show with FormUi::within"]
pub struct FormDialog<'a> {
    salt: KeyedSalt,
    headline: String,
    open: &'a mut bool,
}

impl<'a> FormDialog<'a> {
    /// `headline` is the title and accessible name; agent key prefix `<id_salt>`.
    pub fn new(id_salt: impl Into<KeyedSalt>, headline: impl Into<String>, open: &'a mut bool) -> Self {
        Self {
            salt: id_salt.into(),
            headline: headline.into(),
            open,
        }
    }
}

impl egui_mineral::form::Container<Fluent> for FormDialog<'_> {
    fn contain(
        self,
        ui: &mut MineralUi<'_, Fluent>,
        body: impl FnOnce(&mut MineralUi<'_, Fluent>, &mut dyn egui_mineral::form::Placement<Fluent>),
    ) -> egui::Response {
        let id = ui.make_persistent_id(self.salt.id_salt());
        let r = crate::surfaces::Dialog::new(self.salt, self.headline).show_modal(ui.rt(), self.open, |ui| {
            egui_mineral::form::Container::contain(egui_mineral::form::Column::new(), ui, body);
        });
        r.response
            .unwrap_or_else(|| ui.interact(egui::Rect::NOTHING, id, egui::Sense::hover()))
    }
}

// Every core kind.
impl egui_mineral::form::DynWidgets for Fluent {
    const WIDGETS: egui_mineral::form::DynTable<Self> = egui_mineral::form::DynTable {
        text: Some(egui_mineral::form::show_field),
        check: Some(egui_mineral::form::show_field),
        switch: Some(egui_mineral::form::show_field),
        number: Some(egui_mineral::form::show_field),
        slider: Some(egui_mineral::form::show_field),
        date: Some(egui_mineral::form::show_field),
        pick: Some(egui_mineral::form::show_field),
        multi_pick: Some(egui_mineral::form::show_field),
    };
}

// Input, or a Textarea past one row; masked is a password input. Enter in an Input submits. Mixed shows blank
// with a "Mixed" placeholder.
/// Placement options of a form text field, set with [`FormUi::show_with`]; single-line fields only.
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct TextProps {
    before: Option<crate::Icon>,
    after: Option<crate::Icon>,
}

impl TextProps {
    /// Icon leading the text ([`Input::icon_before`]).
    pub fn icon_before(mut self, icon: impl Into<crate::Icon>) -> Self {
        self.before = Some(icon.into());
        self
    }

    /// Icon trailing the text ([`Input::icon_after`]).
    pub fn icon_after(mut self, icon: impl Into<crate::Icon>) -> Self {
        self.after = Some(icon.into());
        self
    }
}

impl FieldWidget<kind::Text, String> for Fluent {
    type Props = TextProps;

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, String, kind::Text>,
        props: &TextProps,
    ) -> egui::Response {
        text(ui, f, props)
    }
}

// Empty text binds `None`.
impl FieldWidget<kind::Text, Option<String>> for Fluent {
    type Props = TextProps;

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Option<String>, kind::Text>,
        props: &TextProps,
    ) -> egui::Response {
        text(ui, f, props)
    }
}

fn text<V: TextValue>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, V, kind::Text>,
    props: &TextProps,
) -> egui::Response
where
    kind::Text: FieldKind<V, Options = egui_mineral::form::TextOptions>,
{
    let spec = f.spec();
    let o = spec.options();
    let label = f.label();
    let single = o.rows == 1;
    let placeholder = placeholder(ui, f, o.placeholder.as_ref());
    let commit = spec.commits_on_submit();
    wrapped(ui, f, true, V::blank, |ui, salt, value, cx| {
        let mut text = value.text();
        let out = if single {
            let mut input = Input::new(salt, label, &mut text)
                .password(o.masked)
                .commit_on_submit(commit)
                .disabled(cx.disabled)
                .validation(cx.validation);
            if let Some(p) = placeholder {
                input = input.placeholder(p);
            }
            if let Some(i) = &props.before {
                input = input.icon_before(*i);
            }
            if let Some(i) = &props.after {
                input = input.icon_after(*i);
            }
            let r = ui.mineral(input);
            typed(ui, r.output().pending, r.into_response(), true)
        } else {
            let mut area = Textarea::new(salt, label, &mut text)
                .rows(u8::try_from(o.rows).unwrap_or(u8::MAX))
                .commit_on_submit(commit)
                .disabled(cx.disabled)
                .validation(cx.validation);
            if let Some(p) = placeholder {
                area = area.placeholder(p);
            }
            let r = ui.mineral(area);
            typed(ui, r.output().pending, r.into_response(), false)
        };
        value.set_text(text);
        out
    })
}

// A button with the field's label; a click activates the field.
impl FieldWidget<kind::Action, Action> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Action, kind::Action>, (): &()) -> egui::Response {
        let (salt, label, disabled) = (f.salt(), f.label().to_owned(), f.disabled());
        f.edit(
            || Action,
            |_| {
                let r = ui
                    .mineral(PushButton::new(salt, label).disabled(disabled))
                    .into_response();
                let clicked = r.clicked();
                (r, Interaction::typing().activate(clicked))
            },
        )
    }

    fn inline_label(_: &egui_mineral::form::FieldSpec<Action, kind::Action>) -> bool {
        true
    }
}

// In a label column the column carries the label, not the control. Mixed is the `mixed` dash.
impl FieldWidget<kind::Check, bool> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Check>, (): &()) -> egui::Response {
        let label = f.label();
        let own = f.label_slot() == LabelSlot::Own;
        let mixed = f.mixed();
        picked(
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
        )
    }
}

// No mixed state: mixed shows off.
impl FieldWidget<kind::Switch, bool> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Switch>, (): &()) -> egui::Response {
        let label = f.label();
        let own = f.label_slot() == LabelSlot::Own;
        picked(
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
        )
    }
}

// The value always holds a choice; mixed shows it.
impl<K: ItemKey + FieldInput> FieldWidget<kind::Pick, K> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, K, kind::Pick>, (): &()) -> egui::Response {
        let label = f.label();
        let items = choices(ui, f.spec().options().items());
        let current = f.value().clone();
        picked(
            ui,
            f,
            true,
            move || current,
            |ui, salt, picked, cx| {
                ui.mineral(
                    Dropdown::new(salt, label, picked)
                        .items(items)
                        .disabled(cx.disabled)
                        .validation(cx.validation),
                )
                .into_response()
            },
        )
    }
}

impl<K: ItemKey + FieldInput> FieldWidget<kind::OptionalPick, Option<K>> for Fluent
where
    Option<K>: FieldInput,
{
    type Props = ();

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Option<K>, kind::OptionalPick>,
        (): &(),
    ) -> egui::Response {
        let label = f.label();
        let items = choices(ui, f.spec().options().items());
        picked(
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
        )
    }
}

impl<K: ItemKey> FieldWidget<kind::MultiPick, Selection<K>> for Fluent {
    type Props = ();

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Selection<K>, kind::MultiPick>,
        (): &(),
    ) -> egui::Response {
        let label = f.label();
        let items = choices(ui, f.spec().options().items());
        picked(ui, f, true, Selection::default, |ui, salt, picked, cx| {
            ui.mineral(
                Dropdown::multi(salt, label, picked)
                    .items(items)
                    .disabled(cx.disabled)
                    .validation(cx.validation),
            )
            .into_response()
        })
    }
}

impl FieldWidget<kind::Date, Option<Date>> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<Date>, kind::Date>, (): &()) -> egui::Response {
        let label = f.label();
        picked(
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
        )
    }
}

// Mixed shows blank until a pick.
impl FieldWidget<kind::Date, Date> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Date, kind::Date>, (): &()) -> egui::Response {
        let label = f.label();
        let (current, mixed) = (*f.value(), f.mixed());
        picked(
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
        )
    }
}

// A step or committed text commits the field; mixed shows blank. Spin buttons always buffer typed text, so
// `commit_on_submit` is moot.
fn number<N: Numeric + FieldInput>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, N, kind::Number>,
) -> egui::Response {
    let label = f.label();
    let o = f.spec().options();
    let range = o.range_for::<N>();
    let suffix = o.suffix.as_ref().map(|s| s.text(ui.i18n()));
    let scrub = o.scrub;
    let placeholder = placeholder(ui, f, None);
    let (current, mixed) = (*f.value(), f.mixed());
    wrapped(
        ui,
        f,
        true,
        || current,
        |ui, salt, n, cx| {
            let (pending, r) = if mixed {
                let mut blank = None;
                let spin = SpinButton::optional(salt, label, range, &mut blank);
                let r = ui.mineral(spin_dress(spin, cx, suffix, placeholder, scrub));
                if let Some(v) = blank {
                    *n = v;
                }
                (r.output().pending, r.into_response())
            } else {
                let spin = SpinButton::new(salt, label, range, n);
                let r = ui.mineral(spin_dress(spin, cx, suffix, placeholder, scrub));
                (r.output().pending, r.into_response())
            };
            stepped(pending, r)
        },
    )
}

macro_rules! number_widgets {
    ($($t:ty),*) => {$(
        impl FieldWidget<kind::Number, $t> for Fluent {
            type Props = ();

            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, $t, kind::Number>, (): &()) -> egui::Response {
                number(ui, f)
            }
        }

        impl FieldWidget<kind::Number, Option<$t>> for Fluent {
            type Props = ();

            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<$t>, kind::Number>, (): &()) -> egui::Response {
                optional_number(ui, f)
            }
        }
    )*};
}

// `SpinButton` per number type, `SpinButton::optional` for `Option`s (clearing binds `None`); generic impls over
// `N` and `Option<N>` would overlap.
number_widgets!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

fn optional_number<N: Numeric + FieldInput<Kind = kind::Number>>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, Option<N>, kind::Number>,
) -> egui::Response {
    let label = f.label();
    let o = f.spec().options();
    let range = o.range_for::<N>();
    let suffix = o.suffix.as_ref().map(|s| s.text(ui.i18n()));
    let scrub = o.scrub;
    let placeholder = placeholder(ui, f, None);
    wrapped(
        ui,
        f,
        true,
        || None,
        |ui, salt, n, cx| {
            let spin = SpinButton::optional(salt, label, range, n);
            let r = ui.mineral(spin_dress(spin, cx, suffix, placeholder, scrub));
            stepped(r.output().pending, r.into_response())
        },
    )
}

fn spin_dress<N: Numeric>(
    spin: SpinButton<'_, N>,
    cx: FieldContext,
    suffix: Option<String>,
    placeholder: Option<String>,
    scrub: Option<ScrubRate>,
) -> SpinButton<'_, N> {
    let mut spin = spin.disabled(cx.disabled).validation(cx.validation);
    if let Some(rate) = scrub {
        spin = spin.scrub(rate);
    }
    if let Some(s) = suffix {
        spin = spin.suffix(s);
    }
    if let Some(p) = placeholder {
        spin = spin.placeholder(p);
    }
    spin
}

// No mixed state: mixed shows the bound value.
impl<N: Numeric + FieldInput> FieldWidget<kind::Slider, N> for Fluent {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, N, kind::Slider>, (): &()) -> egui::Response {
        let label = f.label();
        let range = f.spec().options().range_for::<N>();
        let current = *f.value();
        wrapped(
            ui,
            f,
            true,
            || current,
            |ui, salt, n, cx| {
                let r = ui
                    .mineral(Slider::new(salt, label, range, n).disabled(cx.disabled))
                    .into_response();
                let edit = Interaction::drag(&r);
                (r, edit)
            },
        )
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
    control: impl FnOnce(&mut MineralUi<'_, Fluent>, KeyedSalt, &mut V, FieldContext) -> (egui::Response, Interaction),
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
    f.edit(blank, |value| {
        field.show(ui, |ui, cx| control(ui, salt, value, cx)).inner
    })
}

// `wrapped` for a control whose change commits the field, as a pick.
fn picked<V: FieldInput, Kd: FieldKind<V>>(
    ui: &mut MineralUi<'_, Fluent>,
    f: &mut FieldCtx<'_, V, Kd>,
    labeled: bool,
    blank: impl FnOnce() -> V,
    control: impl FnOnce(&mut MineralUi<'_, Fluent>, KeyedSalt, &mut V, FieldContext) -> egui::Response,
) -> egui::Response {
    wrapped(ui, f, labeled, blank, |ui, salt, value, cx| {
        stepped(false, control(ui, salt, value, cx))
    })
}

// A step or a pick commits the field.
fn stepped(pending: bool, r: egui::Response) -> (egui::Response, Interaction) {
    let edit = Interaction::commit().pending(pending).blur(r.lost_focus());
    (r, edit)
}

// Text commits on blur; Enter in a single-line input asks to submit.
fn typed(ui: &MineralUi<'_, Fluent>, pending: bool, r: egui::Response, single: bool) -> (egui::Response, Interaction) {
    let lost = r.lost_focus();
    let enter = lost && single && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let edit = Interaction::typing().pending(pending).blur(lost).submit(enter);
    (r, edit)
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

// Text field values: `String`, or `Option<String>` where empty text is `None`.
trait TextValue: FieldInput
where
    kind::Text: FieldKind<Self, Options = egui_mineral::form::TextOptions>,
{
    fn blank() -> Self;
    fn text(&self) -> String;
    fn set_text(&mut self, text: String);
}

impl TextValue for String {
    fn blank() -> Self {
        Self::new()
    }

    fn text(&self) -> String {
        self.clone()
    }

    fn set_text(&mut self, text: String) {
        *self = text;
    }
}

impl TextValue for Option<String> {
    fn blank() -> Self {
        None
    }

    fn text(&self) -> String {
        self.clone().unwrap_or_default()
    }

    fn set_text(&mut self, text: String) {
        *self = (!text.is_empty()).then_some(text);
    }
}
