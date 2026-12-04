use super::{TextChrome, TextField};
use crate::{
    form::{FieldCtx, FieldInput, FieldKind, FieldWidget, Interaction, LabelSlot, TextOptions, kind},
    icon::Icon,
    widget::MineralUi,
};

/// Placement options of a form text or number field ([`kind::Text`], [`kind::Number`]), set with
/// [`FormUi::show_with`](crate::form::FormUi::show_with).
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct TextProps {
    pub(crate) icon: Option<Icon>,
    pub(crate) trailing_decoration: Option<Icon>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
}

impl TextProps {
    /// Leading icon ([`TextField::icon`]).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Non-interactive trailing icon ([`TextField::trailing_decoration`]).
    pub fn trailing_decoration(mut self, icon: impl Into<Icon>) -> Self {
        self.trailing_decoration = Some(icon.into());
        self
    }

    /// Text before the value ([`TextField::prefix`]).
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Text after the value ([`TextField::suffix`]); on a number field it replaces the spec's unit suffix.
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }
}

// A `TextField`; Enter in a single row submits. Mixed shows blank with a "Mixed" placeholder.
impl<K: TextChrome> FieldWidget<kind::Text, String> for K {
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
impl<K: TextChrome> FieldWidget<kind::Text, Option<String>> for K {
    type Props = TextProps;

    fn show(
        ui: &mut MineralUi<'_, Self>,
        f: &mut FieldCtx<'_, Option<String>, kind::Text>,
        props: &TextProps,
    ) -> egui::Response {
        text(ui, f, props)
    }
}

fn text<K: TextChrome, V: TextValue>(
    ui: &mut MineralUi<'_, K>,
    f: &mut FieldCtx<'_, V, kind::Text>,
    props: &TextProps,
) -> egui::Response
where
    kind::Text: FieldKind<V, Options = TextOptions>,
{
    let spec = f.spec();
    let o = spec.options();
    let placeholder = f
        .mixed_hint(ui.i18n())
        .or_else(|| o.placeholder.as_ref().map(|p| p.text(ui.i18n())));
    let error = f.visible_error().map(|e| e.message(ui.i18n()));
    let (salt, label, required, disabled) = (f.salt(), f.label(), f.required(), f.disabled());
    let (supporting, visible) = (f.supporting(), f.label_slot() != LabelSlot::External);
    let (masked, rows, commit) = (o.masked, o.rows, spec.commits_on_submit());
    let (response, draft) = f.edit_or_blank(V::blank, |value| {
        let mut text = value.text();
        let mut tf = TextField::<K>::new(salt, label, &mut text)
            .label_visible(visible)
            .required(required)
            .masked(masked)
            .rows(rows)
            .disabled(disabled)
            .commit_on_submit(commit)
            .maybe_error(error);
        if let Some(p) = placeholder {
            tf = tf.placeholder(p);
        }
        if let Some(h) = supporting {
            tf = tf.supporting(h);
        }
        if let Some(i) = props.icon {
            tf = tf.icon(i);
        }
        if let Some(i) = props.trailing_decoration {
            tf = tf.trailing_decoration(i);
        }
        if let Some(p) = &props.prefix {
            tf = tf.prefix(p.clone());
        }
        if let Some(s) = &props.suffix {
            tf = tf.suffix(s.clone());
        }
        let r = ui.mineral(tf);
        let lost = r.lost_focus();
        let edit = Interaction::typing()
            .pending(r.output().pending)
            .blur(lost)
            .submit(r.output().submitted);
        let draft = r.output().draft.clone().map(|t| {
            let mut draft = value.clone();
            draft.set_text(t);
            draft
        });
        value.set_text(text);
        ((r.into_response(), draft), edit)
    });
    if let Some(draft) = draft {
        f.pending_value(draft);
    }
    response
}

// Text field values: `String`, or `Option<String>` where empty text is `None`.
trait TextValue: FieldInput {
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
