use crate::Material;
use crate::MaterialExt;
use crate::msg;
use egui_mineral::date::Date;
use egui_mineral::form::{
    Action, FieldCtx, FieldInput, FieldKind, FieldWidget, Form, FormFields, FormModel, FormResponse, FormUi,
    Interaction, LabelSlot, ListAction, ListControl, SubmitControl, kind,
};
use egui_mineral::i18n::DirectionExt as _;
use egui_mineral::range::Numeric;
use egui_mineral::select::{ItemKey, Selection};
use egui_mineral::semantic::{self, KeyedSalt, Role, SemanticNode, StableId};
use egui_mineral::widget::MineralUi;

use crate::actions::PushButton;
use crate::selection::{CheckButton, DatePicker, DisplayMode, Select, Switch, ValueSlider};
use crate::spec::tokens::filled_text_field as m;
use crate::text_inputs::TextField;
use crate::widget::parts;

mod sealed {
    pub trait Sealed {}
    impl<T: egui_mineral::form::FormModel> Sealed for egui_mineral::form::Form<'_, T> {}
}

/// Shows a core [`Form`](struct@Form) with Material fields ([`FieldWidget`] for each core [`kind`]); sealed. The submit is a
/// filled [`PushButton`] after the fields; form errors use the field error style; a required field's label gets a
/// `*`.
pub trait FormExt<T: FormModel>: sealed::Sealed {
    /// `add` places the fields.
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Material>,
        add: impl FnOnce(&mut FormUi<'_, '_, Material, T>) -> R,
    ) -> FormResponse<T, R>;

    /// Every declared field in declaration order.
    fn show_all(self, ui: &mut MineralUi<'_, Material>) -> FormResponse<T>
    where
        T: FormFields<Material>;
}

impl<T: FormModel> FormExt<T> for Form<'_, T> {
    fn show<R>(
        self,
        ui: &mut MineralUi<'_, Material>,
        add: impl FnOnce(&mut FormUi<'_, '_, Material, T>) -> R,
    ) -> FormResponse<T, R> {
        self.show_with(ui, |f| {
            let r = add(f);
            f.footer();
            r
        })
    }

    fn show_all(self, ui: &mut MineralUi<'_, Material>) -> FormResponse<T>
    where
        T: FormFields<Material>,
    {
        self.show_with(ui, |f| {
            f.rest();
            f.footer();
        })
    }
}

impl egui_mineral::form::FormKit for Material {
    fn section(ui: &mut MineralUi<'_, Self>, key: StableId, title: &str) -> egui::Response {
        heading(ui, key, title)
    }

    // Primary 2dp line: MD3 has no list drop indicator (docs/divergences.md).
    fn drop_indicator(ui: &mut MineralUi<'_, Self>, span: egui::Rangef, y: f32) {
        let color = ui.tokens().role(crate::spec::ColorRole::Primary);
        ui.painter().hline(span, y, egui::Stroke::new(2.0, color));
    }

    // MD3 has no form spacing: egui's item spacing (docs/divergences.md).
    fn spacing(ui: &MineralUi<'_, Self>) -> egui_mineral::form::FormSpacing {
        egui_mineral::form::FormSpacing::from_style(ui.spacing())
    }

    // Form-level errors read as a text field's error supporting text.
    fn form_error(ui: &mut MineralUi<'_, Self>, _: &KeyedSalt, error: &str) -> egui::Response {
        let color = ui.tokens().role(m::ERROR_SUPPORTING_COLOR);
        parts::type_label(ui, error, m::SUPPORTING_FONT, color, 0)
    }

    // Body and labels as the form grid's labels, notes as supporting text.
    fn text(ui: &mut MineralUi<'_, Self>, text: &str, role: egui_mineral::form::TextRole) -> egui::Response {
        let (scale, color) = text_style(ui, role);
        let r = parts::type_label(ui, text, scale, color, 0);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        r
    }

    fn text_size(
        ui: &MineralUi<'_, Self>,
        text: &str,
        role: egui_mineral::form::TextRole,
        wrap_width: f32,
    ) -> egui::Vec2 {
        let (scale, color) = text_style(ui, role);
        parts::type_wrapped(ui.painter(), text, scale, color, wrap_width, 0).size()
    }
}

fn text_style(
    ui: &MineralUi<'_, Material>,
    role: egui_mineral::form::TextRole,
) -> (crate::spec::TypeScale, egui::Color32) {
    use egui_mineral::form::TextRole;
    match role {
        TextRole::Note => (m::SUPPORTING_FONT, ui.tokens().role(m::SUPPORTING_COLOR)),
        TextRole::Heading => (crate::spec::TypeScale::TitleSmall, ui.tokens().color.on_surface),
        _ => (crate::spec::TypeScale::BodyLarge, ui.tokens().color.on_surface),
    }
}

impl egui_mineral::form::FormKitControls for Material {
    fn submit(ui: &mut MineralUi<'_, Self>, c: &SubmitControl<'_>) -> egui::Response {
        let label = c.label.map_or_else(|| crate::tr(ui.i18n(), msg::SUBMIT), str::to_owned);
        ui.mineral(PushButton::new(c.form_salt.child("submit"), label).disabled(!c.enabled))
            .into_response()
    }

    fn divider(ui: &mut MineralUi<'_, Self>) -> egui::Response {
        let salt = ui.next_auto_id().value();
        ui.mineral(crate::containment::Divider::new(("form-divider", salt)))
            .into_response()
    }

    // Text button for adding, standard icon buttons for item changes.
    type Glyph = egui_mineral::icon::Icon;

    // Add: a text button; the others icon buttons whose tooltip defaults to their label.
    fn list_control(
        ui: &mut MineralUi<'_, Self>,
        salt: KeyedSalt,
        control: ListControl<'_, Self::Glyph>,
    ) -> egui::Response {
        use crate::icons::{ICON_ADD, ICON_ARROW_DOWNWARD, ICON_ARROW_UPWARD, ICON_DELETE, ICON_DRAG_INDICATOR};
        let icon = control.glyph.unwrap_or_else(|| {
            match control.action {
                ListAction::Add => ICON_ADD,
                ListAction::MoveUp => ICON_ARROW_UPWARD,
                ListAction::MoveDown => ICON_ARROW_DOWNWARD,
                ListAction::Drag => ICON_DRAG_INDICATOR,
                _ => ICON_DELETE,
            }
            .into()
        });
        if control.action == ListAction::Add {
            let button = PushButton::new(salt, control.label)
                .variant(crate::actions::ButtonVariant::Text)
                .icon(icon)
                .disabled(!control.enabled);
            let r = ui.mineral(button).into_response();
            return match control.tooltip {
                Some(t) => r.on_hover_text(t),
                None => r,
            };
        }
        let button = crate::actions::IconButton::new(salt, icon, control.label).disabled(!control.enabled);
        ui.mineral(button)
            .into_response()
            .on_hover_text(control.tooltip.unwrap_or(control.label))
    }
}

/// Modal [`Dialog`](crate::containment::Dialog) of form content, a form [`Container`](egui_mineral::form::Container) shown with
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

impl egui_mineral::form::Container<Material> for FormDialog<'_> {
    fn contain(
        self,
        ui: &mut MineralUi<'_, Material>,
        body: impl FnOnce(&mut MineralUi<'_, Material>, &mut dyn egui_mineral::form::Placement<Material>),
    ) -> egui::Response {
        let id = ui.make_persistent_id(self.salt.id_salt());
        let r = crate::containment::Dialog::new(self.salt, self.headline).show_modal(ui.rt(), self.open, |ui| {
            egui_mineral::form::Container::contain(egui_mineral::form::Column::new(), ui, body);
        });
        r.response
            .unwrap_or_else(|| ui.interact(egui::Rect::NOTHING, id, egui::Sense::hover()))
    }
}

// Every core kind; Number needs `extras` (NumberField).
impl egui_mineral::form::DynWidgets for Material {
    const WIDGETS: egui_mineral::form::DynTable<Self> = egui_mineral::form::DynTable {
        text: Some(egui_mineral::form::show_field),
        check: Some(egui_mineral::form::show_field),
        switch: Some(egui_mineral::form::show_field),
        #[cfg(feature = "extras")]
        number: Some(egui_mineral::form::show_field),
        #[cfg(not(feature = "extras"))]
        number: None,
        slider: Some(egui_mineral::form::show_field),
        date: Some(egui_mineral::form::show_field),
        pick: Some(egui_mineral::form::show_field),
        multi_pick: Some(egui_mineral::form::show_field),
    };
}

// TextField; Enter in a single row submits. Mixed shows blank, with a "Mixed" placeholder once focused (MD3
// shows placeholders only above a floating label).
/// Placement options of a form text field, set with [`FormUi::show_with`].
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct TextProps {
    icon: Option<crate::Icon>,
    prefix: Option<String>,
    suffix: Option<String>,
}

impl TextProps {
    /// Leading icon ([`TextField::icon`]).
    pub fn icon_before(mut self, icon: impl Into<crate::Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Text before the input ([`TextField::prefix`]).
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Text after the input ([`TextField::suffix`]).
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }
}

impl FieldWidget<kind::Text, String> for Material {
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
impl FieldWidget<kind::Text, Option<String>> for Material {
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
    ui: &mut MineralUi<'_, Material>,
    f: &mut FieldCtx<'_, V, kind::Text>,
    props: &TextProps,
) -> egui::Response
where
    kind::Text: FieldKind<V, Options = egui_mineral::form::TextOptions>,
{
    let (error, label) = decor(ui, f);
    let visible = own_label(f);
    let spec = f.spec();
    let o = spec.options();
    let placeholder = placeholder(ui, f, o.placeholder.as_ref());
    let supporting = f.supporting();
    let (salt, disabled) = (f.salt(), f.disabled());
    f.edit(V::blank, |value| {
        let mut text = value.text();
        let mut tf = TextField::new(salt, label, &mut text)
            .label_visible(visible)
            .masked(o.masked)
            .rows(o.rows)
            .disabled(disabled)
            .commit_on_submit(spec.commits_on_submit())
            .maybe_error(error);
        if let Some(p) = placeholder {
            tf = tf.placeholder(p);
        }
        if let Some(h) = supporting {
            tf = tf.supporting(h);
        }
        if let Some(i) = &props.icon {
            tf = tf.icon(*i);
        }
        if let Some(p) = &props.prefix {
            tf = tf.prefix(p.clone());
        }
        if let Some(p) = &props.suffix {
            tf = tf.suffix(p.clone());
        }
        let r = ui.mineral(tf);
        let lost = r.lost_focus();
        let enter = lost && o.rows == 1 && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let edit = Interaction::typing()
            .pending(r.output().pending)
            .blur(lost)
            .submit(enter);
        value.set_text(text);
        (r.into_response(), edit)
    })
}

// A button with the field's label; a click activates the field.
impl FieldWidget<kind::Action, Action> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Action, kind::Action>, (): &()) -> egui::Response {
        let (salt, label, disabled) = (f.salt(), f.label().to_owned(), f.disabled());
        f.edit(
            || Action,
            |_| {
                let r = ui
                    .mineral(
                        PushButton::new(salt, label)
                            .variant(crate::actions::ButtonVariant::Tonal)
                            .disabled(disabled),
                    )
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

impl FieldWidget<kind::Check, bool> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Check>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let visible = own_label(f);
        let supporting = f.supporting().filter(|_| error.is_none());
        let (salt, disabled, mixed) = (f.salt(), f.disabled(), f.mixed());
        let rt = ui.rt();
        f.edit(
            || false,
            |on| {
                ui.scope(|ui| {
                    let r = rt.ui(ui).mineral(
                        CheckButton::new(salt, label, on)
                            .indeterminate(mixed)
                            .disabled(disabled)
                            .maybe_error(error)
                            .label_visible(visible),
                    );
                    if let Some(h) = supporting {
                        let t = rt.tokens();
                        parts::type_label(ui, h, m::SUPPORTING_FONT, t.role(m::SUPPORTING_COLOR), 0);
                    }
                    (r.response().clone(), Interaction::commit().blur(r.lost_focus()))
                })
                .inner
            },
        )
    }
}

// MD3 switches have no error or mixed state: the error or help text goes below; mixed shows off.
impl FieldWidget<kind::Switch, bool> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, bool, kind::Switch>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let visible = own_label(f);
        let supporting = f.supporting();
        let (salt, disabled) = (f.salt(), f.disabled());
        below(ui, error.as_deref(), supporting, |ui| {
            f.edit(
                || false,
                |on| {
                    let r = ui.mineral(Switch::new(salt, label, on).label_visible(visible).disabled(disabled));
                    (r.response().clone(), Interaction::commit().blur(r.lost_focus()))
                },
            )
        })
    }
}

// The value always holds a choice; mixed shows it.
impl<K: ItemKey + FieldInput> FieldWidget<kind::Pick, K> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, K, kind::Pick>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let visible = own_label(f);
        let items = choices(ui, f.spec().options().items());
        let supporting = f.supporting();
        let (salt, disabled, current) = (f.salt(), f.disabled(), f.value().clone());
        f.edit(
            move || current,
            |picked| {
                let mut select = Select::new(salt, label, picked)
                    .label_visible(visible)
                    .items(items)
                    .disabled(disabled)
                    .maybe_error(error);
                if let Some(h) = supporting {
                    select = select.supporting(h);
                }
                let r = ui.mineral(select);
                (r.response().clone(), Interaction::commit().blur(r.lost_focus()))
            },
        )
    }
}

impl<K: ItemKey + FieldInput> FieldWidget<kind::OptionalPick, Option<K>> for Material
where
    Option<K>: FieldInput,
{
    type Props = ();

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Option<K>, kind::OptionalPick>,
        (): &(),
    ) -> egui::Response {
        let (error, label) = decor(ui, f);
        let visible = own_label(f);
        let items = choices(ui, f.spec().options().items());
        let supporting = f.supporting();
        let (salt, disabled) = (f.salt(), f.disabled());
        f.edit(
            || None,
            |picked| {
                let mut select = Select::optional(salt, label, picked)
                    .label_visible(visible)
                    .items(items)
                    .disabled(disabled)
                    .maybe_error(error);
                if let Some(h) = supporting {
                    select = select.supporting(h);
                }
                let r = ui.mineral(select);
                (r.response().clone(), Interaction::commit().blur(r.lost_focus()))
            },
        )
    }
}

impl<K: ItemKey> FieldWidget<kind::MultiPick, Selection<K>> for Material {
    type Props = ();

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Selection<K>, kind::MultiPick>,
        (): &(),
    ) -> egui::Response {
        let (error, label) = decor(ui, f);
        let visible = own_label(f);
        let items = choices(ui, f.spec().options().items());
        let supporting = f.supporting();
        let (salt, disabled) = (f.salt(), f.disabled());
        f.edit(Selection::default, |picked| {
            let mut select = Select::multi(salt, label, picked)
                .label_visible(visible)
                .items(items)
                .disabled(disabled)
                .maybe_error(error);
            if let Some(h) = supporting {
                select = select.supporting(h);
            }
            let r = ui.mineral(select);
            (r.response().clone(), Interaction::commit().blur(r.lost_focus()))
        })
    }
}

// Docked DatePicker in input mode.
impl FieldWidget<kind::Date, Option<Date>> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<Date>, kind::Date>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let d = Dress::of(f, error);
        let salt = f.salt();
        f.edit(
            || None,
            |day| (date_picker(ui, salt, label, d, day), Interaction::commit()),
        )
    }
}

// Mixed shows blank.
impl FieldWidget<kind::Date, Date> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Date, kind::Date>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let d = Dress::of(f, error);
        let (salt, mixed, current) = (f.salt(), f.mixed(), *f.value());
        f.edit(
            move || current,
            |day| {
                let mut value = (!mixed).then_some(*day);
                let r = date_picker(ui, salt, label, d, &mut value);
                if let Some(v) = value {
                    *day = v;
                }
                (r, Interaction::commit())
            },
        )
    }
}

// A step or committed text commits the field; mixed shows blank.
#[cfg(feature = "extras")]
fn number<N: Numeric + FieldInput>(
    ui: &mut MineralUi<'_, Material>,
    f: &mut FieldCtx<'_, N, kind::Number>,
) -> egui::Response {
    let (error, label) = decor(ui, f);
    let o = f.spec().options();
    let d = Dress::of(f, error);
    let x = NumberExtras::of(ui, f);
    let range = o.range_for::<N>();
    let (salt, mixed, current) = (f.salt(), f.mixed(), *f.value());
    f.edit(
        move || current,
        |n| {
            let (pending, r) = if mixed {
                let mut blank = None;
                let r = number_field(
                    ui,
                    crate::extras::NumberField::optional(salt, label, range, &mut blank),
                    d,
                    x,
                );
                if let Some(v) = blank {
                    *n = v;
                }
                r
            } else {
                number_field(ui, crate::extras::NumberField::new(salt, label, range, n), d, x)
            };
            let edit = Interaction::commit().pending(pending).blur(r.lost_focus());
            (r, edit)
        },
    )
}

#[cfg(feature = "extras")]
macro_rules! number_widgets {
    ($($t:ty),*) => {$(
        impl FieldWidget<kind::Number, $t> for Material {
            type Props = ();

            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, $t, kind::Number>, (): &()) -> egui::Response {
                number(ui, f)
            }
        }

        impl FieldWidget<kind::Number, Option<$t>> for Material {
            type Props = ();

            fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, Option<$t>, kind::Number>, (): &()) -> egui::Response {
                optional_number(ui, f)
            }
        }
    )*};
}

// `NumberField` per number type, `NumberField::optional` for `Option`s (clearing binds `None`); generic impls over
// `N` and `Option<N>` would overlap.
#[cfg(feature = "extras")]
number_widgets!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

#[cfg(feature = "extras")]
fn optional_number<N: Numeric + FieldInput<Kind = kind::Number>>(
    ui: &mut MineralUi<'_, Material>,
    f: &mut FieldCtx<'_, Option<N>, kind::Number>,
) -> egui::Response {
    let (error, label) = decor(ui, f);
    let o = f.spec().options();
    let d = Dress::of(f, error);
    let x = NumberExtras::of(ui, f);
    let range = o.range_for::<N>();
    let salt = f.salt();
    f.edit(
        || None,
        |n| {
            let (pending, r) = number_field(ui, crate::extras::NumberField::optional(salt, label, range, n), d, x);
            let edit = Interaction::commit().pending(pending).blur(r.lost_focus());
            (r, edit)
        },
    )
}

#[cfg(feature = "extras")]
fn number_field<N: Numeric>(
    ui: &mut MineralUi<'_, Material>,
    field: crate::extras::NumberField<'_, N>,
    d: Dress<'_>,
    x: NumberExtras,
) -> (bool, egui::Response) {
    let mut field = field
        .maybe_error(d.error)
        .label_visible(d.visible)
        .disabled(d.disabled)
        .commit_on_submit(x.commit);
    if let Some(h) = d.supporting {
        field = field.supporting(h);
    }
    if let Some(s) = x.suffix {
        field = field.suffix(s);
    }
    if let Some(p) = x.placeholder {
        field = field.placeholder(p);
    }
    if let Some(rate) = x.scrub {
        field = field.scrub(rate);
    }
    let r = ui.mineral(field);
    (r.output().pending, r.into_response())
}

// MD3 sliders have no error or mixed state: the error or help text goes below. Without a range it spans `N`.
impl<N: Numeric + FieldInput> FieldWidget<kind::Slider, N> for Material {
    type Props = ();

    fn show(ui: &mut MineralUi<'_, Self>, f: &mut FieldCtx<'_, N, kind::Slider>, (): &()) -> egui::Response {
        let (error, label) = decor(ui, f);
        let range = f.spec().options().range_for::<N>();
        let supporting = f.supporting();
        let (salt, disabled, current) = (f.salt(), f.disabled(), *f.value());
        below(ui, error.as_deref(), supporting, |ui| {
            f.edit(
                move || current,
                |n| {
                    let r = ui.mineral(ValueSlider::new(salt, label, range, n).disabled(disabled));
                    (r.response().clone(), Interaction::drag(r.response()))
                },
            )
        })
    }
}

// Field chrome shared by the date and number inputs.
struct Dress<'a> {
    error: Option<String>,
    visible: bool,
    supporting: Option<&'a str>,
    disabled: bool,
}

impl<'a> Dress<'a> {
    fn of<V: FieldInput, Kd: FieldKind<V>>(f: &FieldCtx<'a, V, Kd>, error: Option<String>) -> Self {
        Self {
            error,
            visible: own_label(f),
            supporting: f.supporting(),
            disabled: f.disabled(),
        }
    }
}

#[cfg(feature = "extras")]
struct NumberExtras {
    commit: bool,
    suffix: Option<String>,
    placeholder: Option<String>,
    scrub: Option<egui_mineral::range::ScrubRate>,
}

#[cfg(feature = "extras")]
impl NumberExtras {
    fn of<V: FieldInput, Kd: FieldKind<V, Options = egui_mineral::form::NumberOptions>>(
        ui: &MineralUi<'_, Material>,
        f: &FieldCtx<'_, V, Kd>,
    ) -> Self {
        Self {
            commit: f.spec().commits_on_submit(),
            suffix: f.spec().options().suffix.as_ref().map(|s| s.text(ui.i18n())),
            placeholder: placeholder(ui, f, None),
            scrub: f.spec().options().scrub,
        }
    }
}

// The "Mixed" hint while mixed, else the field's own.
fn placeholder<V: FieldInput, Kd: FieldKind<V>>(
    ui: &MineralUi<'_, Material>,
    f: &FieldCtx<'_, V, Kd>,
    own: Option<&egui_mineral::form::Label>,
) -> Option<String> {
    f.mixed_hint(ui.i18n()).or_else(|| own.map(|p| p.text(ui.i18n())))
}

fn choices<K: Clone>(ui: &MineralUi<'_, Material>, items: &[(K, egui_mineral::form::Label)]) -> Vec<(K, String)> {
    items.iter().map(|(k, l)| (k.clone(), l.text(ui.i18n()))).collect()
}

fn date_picker(
    ui: &mut MineralUi<'_, Material>,
    salt: egui_mineral::semantic::KeyedSalt,
    label: String,
    d: Dress<'_>,
    value: &mut Option<Date>,
) -> egui::Response {
    let mut picker = DatePicker::new(salt, label, value)
        .label_visible(d.visible)
        .input_mode(DisplayMode::Input)
        .disabled(d.disabled)
        .maybe_error(d.error);
    if let Some(h) = d.supporting {
        picker = picker.supporting(h);
    }
    picker.show(ui).response
}

// `add`, then the error, or else the help text, as text field supporting text.
fn below<R>(
    ui: &mut MineralUi<'_, Material>,
    error: Option<&str>,
    supporting: Option<&str>,
    add: impl FnOnce(&mut MineralUi<'_, Material>) -> R,
) -> R {
    let rt = ui.rt();
    ui.scope(|ui| {
        let ui = &mut rt.ui(ui);
        let r = add(ui);
        let t = rt.tokens();
        if let Some(e) = error {
            parts::type_label(ui, e, m::SUPPORTING_FONT, t.role(m::ERROR_SUPPORTING_COLOR), 0);
        } else if let Some(h) = supporting {
            parts::type_label(ui, h, m::SUPPORTING_FONT, t.role(m::SUPPORTING_COLOR), 0);
        }
        r
    })
    .inner
}

// Title small, as a form grid section.
pub(crate) fn heading(ui: &mut MineralUi<'_, Material>, key: StableId, title: &str) -> egui::Response {
    let color = ui.tokens().color.on_surface_variant;
    let g = parts::type_wrapped(
        ui.painter(),
        title,
        crate::spec::TypeScale::TitleSmall,
        color,
        ui.available_width(),
        0,
    );
    let width = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, g.size().y), egui::Sense::hover());
    let x = ui.i18n().direction().start_x(rect, egui::Rangef::new(0.0, g.size().x));
    ui.painter()
        .galley(egui::pos2(x, rect.top()), g, egui::Color32::PLACEHOLDER);
    semantic::emit(ui.ctx(), Some(r.id), r.rect, || {
        SemanticNode::new(key, Role::Heading, title)
    });
    r
}

// Material has no horizontal field layout: a label column falls back to the field's own label.
fn own_label<V: FieldInput, Kd: FieldKind<V>>(f: &FieldCtx<'_, V, Kd>) -> bool {
    f.label_slot() != LabelSlot::External
}

// Shown error text and the label, starred when required.
fn decor<V: FieldInput, Kd: FieldKind<V>>(
    ui: &MineralUi<'_, Material>,
    f: &FieldCtx<'_, V, Kd>,
) -> (Option<String>, String) {
    let label = if f.required() {
        format!("{}*", f.label())
    } else {
        f.label().to_owned()
    };
    (f.visible_error().map(|e| e.message(ui.i18n())), label)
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
