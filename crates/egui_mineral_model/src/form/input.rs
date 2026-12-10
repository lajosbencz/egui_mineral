use std::borrow::Cow;

use jiff::civil::Date;

use crate::{
    i18n::{I18n, IntoMessage, Message},
    range::{Numeric, RangeModel, ScrubRate},
    select::Selection,
};

/// Text of a label or help line: literal, or a catalog message resolved at display time. A help line of a missing
/// message or attribute is hidden ([`Self::optional`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Label {
    /// Shown as is.
    Text(Cow<'static, str>),
    /// Message id of an app catalog or localizer.
    Message(&'static str),
    /// Fluent attribute of a message: `(message id, attribute)`.
    Attribute(&'static str, &'static str),
}

impl Label {
    /// Attribute `attribute` of `message`: `Label::attribute(msg::SIGNUP_EMAIL, "supporting")`.
    pub fn attribute(message: impl IntoMessage<'static, 0>, attribute: &'static str) -> Self {
        Self::Attribute(message.into_message().id(), attribute)
    }

    /// Text in the active locale; a missing message shows its id.
    pub fn text(&self, i18n: &I18n) -> String {
        match self {
            Self::Text(t) => t.to_string(),
            Self::Message(id) => i18n.lookup(id, &[]),
            Self::Attribute(id, _) => self.optional(i18n).unwrap_or_else(|| (*id).to_owned()),
        }
    }

    /// Text in the active locale; `None` for a missing message or attribute.
    pub fn optional(&self, i18n: &I18n) -> Option<String> {
        match self {
            Self::Text(t) => Some(t.to_string()),
            Self::Message(id) => i18n.message(id),
            Self::Attribute(id, a) => i18n.attribute(crate::i18n::__private::message(id, []), a),
        }
    }
}

impl From<&'static str> for Label {
    fn from(text: &'static str) -> Self {
        Self::Text(Cow::Borrowed(text))
    }
}

impl From<String> for Label {
    fn from(text: String) -> Self {
        Self::Text(Cow::Owned(text))
    }
}

impl From<Message<'static, 0>> for Label {
    fn from(message: Message<'static, 0>) -> Self {
        Self::Message(message.id())
    }
}

/// Value of a form field: any `Clone + PartialEq` type; its [`FieldKind`] reads it.
pub trait FieldValue: Clone + PartialEq {}

impl<V: Clone + PartialEq> FieldValue for V {}

/// Default widget kind of a value type, for fields without `#[form(kind = ..)]`.
pub trait FieldInput: FieldValue {
    /// Widget kind of a field of this type unless `#[form(kind = ..)]` picks another.
    type Kind: FieldKind<Self>;
}

/// Widget family a field of value `V` renders as, and how it reads the value: blankness for optional fields and
/// what counts as an edit (the form compares the value before and after its widget ran). Stylekits implement
/// `egui_mineral::form::FieldWidget` per kind and value; apps add kinds with their own marker types.
pub trait FieldKind<V: ?Sized> {
    /// Presentation options of the kind, set on [`FieldSpec`](super::FieldSpec).
    type Options: Default;

    /// Blank text, unchecked, nothing picked; optional fields skip their checks while blank. Default `false`.
    fn is_blank(_value: &V) -> bool {
        false
    }

    /// `after` holds the same value as `before`, ignoring view state such as a focused item; default `==`.
    fn same(after: &V, before: &V) -> bool
    where
        V: PartialEq,
    {
        after == before
    }

    /// Brings `value` within `options` for values that did not come through a widget (loaded files, an API), e.g.
    /// a number into its range and onto its step, keeping digits beyond those shown, NaN to the in-range value
    /// nearest 0; returns whether it changed. Default: unchanged.
    fn conform(_value: &mut V, _options: &Self::Options) -> bool {
        false
    }
}

/// Widget kinds of the core value types.
pub mod kind {
    /// Text input.
    #[derive(Debug)]
    pub enum Text {}
    /// Checkbox.
    #[derive(Debug)]
    pub enum Check {}
    /// On/off switch.
    #[derive(Debug)]
    pub enum Switch {}
    /// Pick one of [`Choices`](super::Choices); the value always holds one. App enums take it as their kind with
    /// `#[derive(Pick)]`.
    #[derive(Debug)]
    pub enum Pick {}
    /// Pick one of [`Choices`](super::Choices) or none: the kind of `Option<T>` for a [`Pick`] `T`.
    #[derive(Debug)]
    pub enum OptionalPick {}
    /// Pick any of [`Choices`](super::Choices).
    #[derive(Debug)]
    pub enum MultiPick {}
    /// Step through [`Choices`](super::Choices) in order as - value +, e.g. line spacings; the value always holds
    /// one. `#[form(choices = .., kind = Steps)]`.
    #[derive(Debug)]
    pub enum Steps {}
    /// Date input.
    #[derive(Debug)]
    pub enum Date {}
    /// Number input with steps.
    #[derive(Debug)]
    pub enum Number {}
    /// Slider over a range.
    #[derive(Debug)]
    pub enum Slider {}
    /// Button of an [`Action`](super::Action) field.
    #[derive(Debug)]
    pub enum Action {}
}

/// Value of a button field: a click is an edit of the field ([`FormEdit::Activated`](super::FormEdit::Activated)),
/// e.g. a variant of the derived edit type, but leaves the form clean and has no rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Action;

impl FieldInput for Action {
    type Kind = kind::Action;
}

impl FieldKind<Action> for kind::Action {
    type Options = ();
}

/// Value that can be blank, so it can be required ([`Required`](super::Required)). Numbers and dates always hold a
/// value; a field that may be empty binds `Option<V>`.
pub trait Blank: FieldValue {
    /// Blank text, unchecked, nothing picked.
    fn is_blank(&self) -> bool;
}

/// Options of a text field.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextOptions {
    /// Masked input (passwords).
    pub masked: bool,
    /// Visible lines; more than one makes Enter insert a newline instead of submitting.
    pub rows: usize,
    /// Shown while empty.
    pub placeholder: Option<Label>,
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            masked: false,
            rows: 1,
            placeholder: None,
        }
    }
}

/// `(value, label)` options of a pick field.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices<T>(Vec<(T, Label)>);

impl<T> Default for Choices<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T, L: Into<Label>> FromIterator<(T, L)> for Choices<T> {
    fn from_iter<I: IntoIterator<Item = (T, L)>>(items: I) -> Self {
        Self(items.into_iter().map(|(v, l)| (v, l.into())).collect())
    }
}

impl<T> Choices<T> {
    /// Options in display order.
    pub fn items(&self) -> &[(T, Label)] {
        &self.0
    }

    /// [`Self::items`] with their labels translated.
    pub fn localized(&self, i18n: &I18n) -> Vec<(T, String)>
    where
        T: Clone,
    {
        self.0.iter().map(|(v, l)| (v.clone(), l.text(i18n))).collect()
    }

    /// Translated labels by [`ChoiceKey`], for pick widgets over any value.
    pub fn indexed(&self, i18n: &I18n) -> Vec<(ChoiceKey, String)> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, (_, l))| (ChoiceKey::new(i, l), l.text(i18n)))
            .collect()
    }

    /// Position of `value` among the options.
    pub fn position(&self, value: &T) -> Option<usize>
    where
        T: PartialEq,
    {
        self.0.iter().position(|(v, _)| v == value)
    }

    /// Value of the option at `index`.
    pub fn value(&self, index: usize) -> Option<&T> {
        self.0.get(index).map(|(v, _)| v)
    }

    fn key_of(&self, value: &T) -> Option<ChoiceKey>
    where
        T: PartialEq,
    {
        let i = self.position(value)?;
        Some(ChoiceKey::new(i, &self.0[i].1))
    }

    /// `pick` on the [`ChoiceKey`] of `value` among the options ([`Self::indexed`]); a picked key writes its option
    /// to `value`. A value among no option has a key of no option.
    pub fn pick_index<R>(&self, value: &mut T, pick: impl FnOnce(&mut ChoiceKey) -> R) -> R
    where
        T: Clone + PartialEq,
    {
        let before = self.key_of(value).unwrap_or(ChoiceKey {
            index: usize::MAX,
            key: Cow::Borrowed(""),
        });
        let mut key = before.clone();
        let r = pick(&mut key);
        if key != before
            && let Some(v) = self.value(key.index)
        {
            *value = v.clone();
        }
        r
    }

    /// [`Self::pick_index`] for a pick that may hold none.
    pub fn pick_optional_index<R>(&self, value: &mut Option<T>, pick: impl FnOnce(&mut Option<ChoiceKey>) -> R) -> R
    where
        T: Clone + PartialEq,
    {
        let before = value.as_ref().and_then(|v| self.key_of(v));
        let mut key = before.clone();
        let r = pick(&mut key);
        if key != before {
            *value = key.and_then(|k| self.value(k.index)).cloned();
        }
        r
    }
}

/// Item key of a pick option: ordered by its position; its agent key is its label's message id, the same in every
/// locale, else its position.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChoiceKey {
    index: usize,
    key: Cow<'static, str>,
}

impl ChoiceKey {
    fn new(index: usize, label: &Label) -> Self {
        let key = match label {
            Label::Text(_) => index.to_string(),
            Label::Message(id) | Label::Attribute(id, _) => crate::semantic::KeyedSalt::from(*id).key().to_owned(),
        };
        Self {
            index,
            key: Cow::Owned(key),
        }
    }

    /// Position among the options.
    pub fn index(&self) -> usize {
        self.index
    }
}

impl crate::semantic::KeySalt for ChoiceKey {
    fn write_key(&self, out: &mut String) {
        out.push_str(&self.key);
    }
}

/// Options of a number field.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct NumberOptions {
    /// Bounds, scale and step; `None` spans the value type.
    pub range: Option<RangeModel>,
    /// Step over [`Self::range`].
    pub step: Option<f64>,
    /// Fraction digits shown, over [`Self::range`]; editors round what is typed to them, stored values keep
    /// theirs ([`FieldKind::conform`]).
    pub decimals: Option<u8>,
    /// Arrow and spin step, over [`Self::range`]; [`Self::step`] still snaps the result.
    pub increment: Option<f64>,
    /// Drag on the input scrubs the value at this rate; `None` leaves the input to the kit's default.
    pub scrub: Option<ScrubRate>,
    /// Unit text after the value, e.g. `mm`.
    pub suffix: Option<Label>,
}

impl NumberOptions {
    /// [`Self::range`], else the span of `N`, with [`Self::step`], [`Self::increment`] and [`Self::decimals`]
    /// applied.
    pub fn range_for<N: Numeric>(&self) -> RangeModel {
        let mut range = self.bounds_for::<N>();
        if let Some(increment) = self.increment {
            range = range.increment(increment);
        }
        if let Some(digits) = self.decimals {
            range = range.fraction_digits(digits);
        }
        range
    }

    // Constraints on the stored value: range and step, not the digits shown.
    fn bounds_for<N: Numeric>(&self) -> RangeModel {
        let range = self
            .range
            .unwrap_or_else(|| RangeModel::new(N::MIN.to_f64(), N::MAX.to_f64()));
        match self.step {
            Some(step) => range.step(step),
            None => range,
        }
    }
}

impl FieldKind<String> for kind::Text {
    type Options = TextOptions;

    fn is_blank(value: &String) -> bool {
        value.is_blank()
    }
}

impl FieldInput for String {
    type Kind = kind::Text;
}

impl Blank for String {
    fn is_blank(&self) -> bool {
        self.trim().is_empty()
    }
}

impl FieldKind<bool> for kind::Check {
    type Options = ();

    fn is_blank(value: &bool) -> bool {
        !value
    }
}

impl FieldKind<bool> for kind::Switch {
    type Options = ();

    fn is_blank(value: &bool) -> bool {
        !value
    }
}

impl FieldInput for bool {
    type Kind = kind::Check;
}

impl Blank for bool {
    fn is_blank(&self) -> bool {
        !self
    }
}

impl<T: Clone + PartialEq> FieldKind<T> for kind::Pick {
    type Options = Choices<T>;
}

impl<T: Clone + PartialEq> FieldKind<T> for kind::Steps {
    type Options = Choices<T>;
}

impl<T: Clone + PartialEq> FieldKind<Option<T>> for kind::OptionalPick {
    type Options = Choices<T>;

    fn is_blank(value: &Option<T>) -> bool {
        value.is_none()
    }
}

impl FieldKind<Option<Date>> for kind::Date {
    type Options = ();

    fn is_blank(value: &Option<Date>) -> bool {
        value.is_none()
    }
}

impl FieldKind<Option<String>> for kind::Text {
    type Options = TextOptions;

    fn is_blank(value: &Option<String>) -> bool {
        value.is_none()
    }
}

/// Kind of a field of `Option<T>` for a `T` of this kind: the same widget, empty allowed.
pub trait OptionalKind {
    /// Kind of the optional field.
    type Optional;
}

impl OptionalKind for kind::Text {
    type Optional = Self;
}

impl OptionalKind for kind::Number {
    type Optional = Self;
}

impl OptionalKind for kind::Date {
    type Optional = Self;
}

impl OptionalKind for kind::Pick {
    type Optional = kind::OptionalPick;
}

impl<T: FieldInput> FieldInput for Option<T>
where
    T::Kind: OptionalKind,
    <T::Kind as OptionalKind>::Optional: FieldKind<Self>,
{
    type Kind = <T::Kind as OptionalKind>::Optional;
}

// `None` is blank: an optional field skips its checks while empty and can be required.
impl<T: FieldValue> Blank for Option<T> {
    fn is_blank(&self) -> bool {
        self.is_none()
    }
}

impl<K: Ord + Clone> FieldKind<Selection<K>> for kind::MultiPick {
    type Options = Choices<K>;

    fn is_blank(value: &Selection<K>) -> bool {
        value.is_empty()
    }

    fn same(after: &Selection<K>, before: &Selection<K>) -> bool {
        after.selected().eq(before.selected())
    }
}

impl<K: Ord + Clone> FieldInput for Selection<K> {
    type Kind = kind::MultiPick;
}

impl<K: Ord + Clone> Blank for Selection<K> {
    fn is_blank(&self) -> bool {
        self.is_empty()
    }
}

impl FieldKind<Date> for kind::Date {
    type Options = ();
}

impl FieldInput for Date {
    type Kind = kind::Date;
}

// Into the range and onto the step of `options`, keeping the stored digits. NaN becomes the in-range value
// nearest 0 under a declared range, else stays.
fn conform_number<N: Numeric>(value: &mut N, options: &NumberOptions) -> bool {
    let v = value.to_f64();
    let bounds = options.bounds_for::<N>();
    let snapped = match (v.is_nan(), options.range) {
        (false, _) => bounds.snap(v),
        (true, Some(_)) => bounds.snap(0.0),
        (true, None) => return false,
    };
    #[expect(clippy::float_cmp, reason = "unchanged means bit for bit")]
    if snapped == v {
        return false;
    }
    *value = N::from_f64(snapped);
    true
}

impl<N: Numeric> FieldKind<N> for kind::Number {
    type Options = NumberOptions;

    fn conform(value: &mut N, options: &NumberOptions) -> bool {
        conform_number(value, options)
    }
}

impl<N: Numeric> FieldKind<N> for kind::Slider {
    type Options = NumberOptions;

    fn conform(value: &mut N, options: &NumberOptions) -> bool {
        conform_number(value, options)
    }
}

impl<N: Numeric> FieldKind<Option<N>> for kind::Number {
    type Options = NumberOptions;

    fn is_blank(value: &Option<N>) -> bool {
        value.is_none()
    }

    fn conform(value: &mut Option<N>, options: &NumberOptions) -> bool {
        value.as_mut().is_some_and(|v| conform_number(v, options))
    }
}

macro_rules! number_input {
    ($($t:ty),*) => {$(
        impl FieldInput for $t {
            type Kind = kind::Number;
        }
    )*};
}

number_input!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);
