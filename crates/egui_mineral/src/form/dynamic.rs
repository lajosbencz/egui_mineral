use std::{collections::BTreeMap, fmt, sync::Arc};

use serde::ser::{Serialize, SerializeMap, Serializer};

use super::{
    Blank, FieldCheck, FieldCtx, FieldInput, FieldKind, FieldPath, FieldSpec, FieldValue, FormFields, FormModel,
    FormUi, Validation, Validator, kind,
};
use crate::{date::Date, i18n::LocaleFormat, select::Selection, widget::MineralUi};

/// Field of kind `Kd` over value `V` described at runtime: the static form's [`FieldSpec`], its initial value and
/// its rules. Built by the per-kind constructors ([`Self::text`], [`Self::switch`], ...).
#[must_use]
pub struct DynCell<V: FieldValue, Kd: FieldKind<V>> {
    spec: FieldSpec<V, Kd>,
    initial: V,
    required: Option<fn(&mut FieldCheck<'_, V>)>,
    checks: Vec<Arc<dyn Validator<V>>>,
}

impl<V: FieldValue, Kd: FieldKind<V>> Clone for DynCell<V, Kd>
where
    Kd::Options: Clone,
{
    fn clone(&self) -> Self {
        Self {
            spec: self.spec.clone(),
            initial: self.initial.clone(),
            required: self.required,
            checks: self.checks.clone(),
        }
    }
}

impl<V: FieldValue + fmt::Debug, Kd: FieldKind<V>> fmt::Debug for DynCell<V, Kd> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DynCell")
            .field("initial", &self.initial)
            .finish_non_exhaustive()
    }
}

impl<V: FieldValue, Kd: FieldKind<V>> DynCell<V, Kd> {
    fn of(spec: FieldSpec<V, Kd>, initial: V) -> Self {
        Self {
            spec,
            initial,
            required: None,
            checks: Vec::new(),
        }
    }

    /// Starting value instead of the kind's empty one.
    pub fn initial(mut self, value: V) -> Self {
        self.initial = value;
        self
    }

    /// Rule run in order on a non-blank value; the first failure wins.
    pub fn check(mut self, validator: impl Validator<V> + 'static) -> Self {
        self.checks.push(Arc::new(validator));
        self
    }

    /// Presentation of the field.
    pub fn spec(&self) -> &FieldSpec<V, Kd> {
        &self.spec
    }

    /// Value a [`DynValues`] starts with.
    pub fn initial_value(&self) -> &V {
        &self.initial
    }

    fn validate(&self, v: &mut Validation<'_, DynForm<'_>>, key: &str, value: &V) {
        let mut c = v.field_named::<Kd, _>(key, value);
        if let Some(required) = self.required {
            required(&mut c);
        }
        for check in &self.checks {
            c.check(|value: &V, locale: &dyn LocaleFormat| check.validate(value, locale));
        }
    }
}

impl<V: Blank, Kd: FieldKind<V>> DynCell<V, Kd> {
    /// Blank fails with [`Required`](super::Required) and the label is marked.
    pub fn required(mut self) -> Self {
        self.required = Some(|c| {
            c.required();
        });
        self
    }
}

impl DynCell<f64, kind::Number> {
    /// Number input; starts at the range minimum, else 0.
    pub fn number(spec: FieldSpec<f64, kind::Number>) -> Self {
        let start = spec.options().range.map_or(0.0, |r| r.min());
        Self::of(spec, start)
    }
}

impl DynCell<f64, kind::Slider> {
    /// Slider; starts at the range minimum, else 0.
    pub fn slider(spec: FieldSpec<f64, kind::Slider>) -> Self {
        let start = spec.options().range.map_or(0.0, |r| r.min());
        Self::of(spec, start)
    }
}

/// Value of a [`DynForm`] field, one variant per value type of the [`DynInput`] kinds. Serializes as the bare value,
/// [`Self::Keys`] as its picked keys.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DynValue {
    /// [`DynInput::Text`].
    Text(String),
    /// [`DynInput::Check`], [`DynInput::Switch`].
    Bool(bool),
    /// [`DynInput::Number`], [`DynInput::Slider`].
    Number(f64),
    /// [`DynInput::Date`].
    Date(Option<Date>),
    /// [`DynInput::Pick`]: the picked choice key.
    Pick(Option<String>),
    /// [`DynInput::MultiPick`]: the picked choice keys.
    Keys(Selection<String>),
}

impl Serialize for DynValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(v) => v.serialize(serializer),
            Self::Bool(v) => v.serialize(serializer),
            Self::Number(v) => v.serialize(serializer),
            Self::Date(v) => v.serialize(serializer),
            Self::Pick(v) => v.serialize(serializer),
            // The picked keys only, not the selection's anchor and mode.
            Self::Keys(v) => serializer.collect_seq(v.selected()),
        }
    }
}

// Field value type stored in one `DynValue` variant.
// Response, edited and the draft as a value of a field shown.
fn shown<V: DynSlot>(out: super::ui::FieldOutcome<V>) -> (egui::Response, bool, Option<DynValue>) {
    (out.response, out.edited, out.draft.map(DynSlot::wrap))
}

trait DynSlot: FieldInput {
    fn slot(value: &mut DynValue) -> Option<&mut Self>;
    fn slot_ref(value: &DynValue) -> Option<&Self>;
    fn wrap(self) -> DynValue;
}

macro_rules! dyn_slots {
    ($($t:ty => $variant:ident),* $(,)?) => {
        $(
            impl DynSlot for $t {
                fn slot(value: &mut DynValue) -> Option<&mut Self> {
                    match value {
                        DynValue::$variant(v) => Some(v),
                        _ => None,
                    }
                }

                fn slot_ref(value: &DynValue) -> Option<&Self> {
                    match value {
                        DynValue::$variant(v) => Some(v),
                        _ => None,
                    }
                }

                fn wrap(self) -> DynValue {
                    DynValue::$variant(self)
                }
            }
        )*
    };
}

dyn_slots!(
    String => Text,
    bool => Bool,
    f64 => Number,
    Option<Date> => Date,
    Option<String> => Pick,
    Selection<String> => Keys,
);

macro_rules! dyn_inputs {
    ($($variant:ident($v:ty, $kd:ident) $(= $ctor:ident: $doc:literal)?),* $(,)?) => {
        /// Field of a [`DynSchema`] with its kind's value type, one variant per core [`kind`] marker.
        #[derive(Clone, Debug)]
        #[non_exhaustive]
        pub enum DynInput {
            $(#[doc = concat!("[`kind::", stringify!($kd), "`].")] $variant(DynCell<$v, kind::$kd>),)*
        }

        $(
            impl From<DynCell<$v, kind::$kd>> for DynInput {
                fn from(cell: DynCell<$v, kind::$kd>) -> Self {
                    Self::$variant(cell)
                }
            }

            $(
                impl DynCell<$v, kind::$kd> {
                    #[doc = $doc]
                    pub fn $ctor(spec: FieldSpec<$v, kind::$kd>) -> Self {
                        Self::of(spec, <$v>::default())
                    }
                }
            )?
        )*

        // `$c` is the cell of whichever variant `$input` holds.
        macro_rules! on_cell {
            ($input:expr, $c:ident => $body:expr) => {
                match $input {
                    $(DynInput::$variant($c) => $body,)*
                }
            };
        }
    };
}

dyn_inputs!(
    Text(String, Text) = text: "Text input; starts empty.",
    Check(bool, Check) = checkbox: "Checkbox; starts unchecked.",
    Switch(bool, Switch) = switch: "On/off switch; starts off.",
    Number(f64, Number),
    Slider(f64, Slider),
    Date(Option<Date>, Date) = date: "Optional date; starts unset.",
    Pick(Option<String>, OptionalPick) = pick: "Pick one choice key; starts with none.",
    MultiPick(Selection<String>, MultiPick) = multi_pick: "Pick any choice keys; starts with none.",
);

/// Field of a [`DynSchema`]: its key and typed input.
#[derive(Clone, Debug)]
pub struct DynField {
    key: String,
    input: DynInput,
}

impl DynField {
    /// `key` names the field: its [`FieldPath::named`] path, salt, agent key part and [`DynValues`] key.
    pub fn new(key: impl Into<String>, input: impl Into<DynInput>) -> Self {
        Self {
            key: key.into(),
            input: input.into(),
        }
    }

    /// Key of the field.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Typed input.
    pub fn input(&self) -> &DynInput {
        &self.input
    }

    fn initial(&self) -> DynValue {
        on_cell!(&self.input, c => initial_of(c))
    }
}

fn initial_of<V: DynSlot, Kd: FieldKind<V>>(cell: &DynCell<V, Kd>) -> DynValue {
    cell.initial.clone().wrap()
}

/// Fields of a form that arrives as data at runtime, e.g. a plugin's or a server's form: built once and shared
/// (`Arc<DynSchema>`), while the values live in a [`DynValues`] the app keeps; a [`DynForm`] binds the two for a
/// [`Form`](struct@super::Form).
#[derive(Clone, Debug, Default)]
pub struct DynSchema {
    fields: Vec<DynField>,
}

impl DynSchema {
    /// Fields in display order; a field whose key repeats an earlier one is dropped.
    pub fn new(fields: impl IntoIterator<Item = DynField>) -> Self {
        let mut out: Vec<DynField> = Vec::new();
        for f in fields {
            if out.iter().any(|o| o.key == f.key) {
                crate::kit::sanitize::report(format_args!("dynamic form field {:?} repeats a key", f.key));
            } else {
                out.push(f);
            }
        }
        Self { fields: out }
    }

    /// Fields in display order.
    pub fn fields(&self) -> &[DynField] {
        &self.fields
    }

    /// Field `key`.
    pub fn field(&self, key: &str) -> Option<&DynField> {
        self.fields.iter().find(|f| f.key == key)
    }

    /// Initial value of every field.
    pub fn values(&self) -> DynValues {
        DynValues(self.fields.iter().map(|f| (f.key.clone(), f.initial())).collect())
    }

    /// Fields of kinds stylekit `K` does not render ([`DynWidgets::WIDGETS`]), in display order; check a schema with
    /// it when it arrives, since such a field is not shown.
    pub fn unsupported<K: DynWidgets>(&self) -> impl Iterator<Item = &DynField> {
        self.fields.iter().filter(|f| !rendered_by::<K>(&f.input))
    }
}

/// Values of a [`DynSchema`]'s fields by key. Serializes as a map of key to value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DynValues(BTreeMap<String, DynValue>);

impl DynValues {
    /// Value of field `key`.
    pub fn get(&self, key: &str) -> Option<&DynValue> {
        self.0.get(key)
    }

    /// Writes `value` to field `key` from code; not a user edit.
    pub fn set(&mut self, key: impl Into<String>, value: DynValue) {
        self.0.insert(key.into(), value);
    }

    /// Values by key, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &DynValue)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }
}

impl Serialize for DynValues {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

/// Form value binding a [`DynSchema`] to its [`DynValues`] for one show. Implements [`FormModel`] and
/// [`FormFields`], so a [`Form`](struct@super::Form) drives it with the same [`FormState`](super::FormState),
/// validators and stylekit [`FieldWidget`](super::FieldWidget)s as a `#[derive(Form)]` type; field `key` is at
/// [`FieldPath::named`]`(key)`, its edits come back as [`DynEdit`]. Cross-field rules go in
/// [`Form::rule`](super::Form::rule) through [`Validation::error_named`](super::Validation::error_named).
#[derive(Debug)]
pub struct DynForm<'a> {
    schema: &'a DynSchema,
    values: &'a mut DynValues,
}

impl<'a> DynForm<'a> {
    /// Fills `values` the schema has no or a mismatched value for with the field's initial value.
    pub fn new(schema: &'a DynSchema, values: &'a mut DynValues) -> Self {
        for f in &schema.fields {
            let fits = values.0.get(&f.key).is_some_and(|v| fits(&f.input, v));
            if !fits {
                values.0.insert(f.key.clone(), f.initial());
            }
        }
        Self { schema, values }
    }

    /// Bound schema.
    pub fn schema(&self) -> &'a DynSchema {
        self.schema
    }

    /// Bound values.
    pub fn values(&self) -> &DynValues {
        self.values
    }
}

fn fits(input: &DynInput, value: &DynValue) -> bool {
    on_cell!(input, c => fits_cell(c, value))
}

fn fits_cell<V: DynSlot, Kd: FieldKind<V>>(_: &DynCell<V, Kd>, value: &DynValue) -> bool {
    V::slot_ref(value).is_some()
}

/// Edit of a [`DynForm`] field: its key and value after the edit.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DynEdit {
    /// Field key.
    pub key: String,
    /// Value after the edit.
    pub value: DynValue,
}

impl FormModel for DynForm<'_> {
    type Context = ();
    type Edit = DynEdit;

    fn apply(&mut self, edit: DynEdit) -> Option<DynEdit> {
        let slot = self.values.0.get_mut(&edit.key)?;
        let old = std::mem::replace(slot, edit.value);
        Some(DynEdit {
            key: edit.key,
            value: old,
        })
    }

    fn edit_path_under(&self, edit: &DynEdit, prefix: Option<&FieldPath>) -> FieldPath {
        FieldPath::under(prefix, &edit.key)
    }

    fn validate(&self, v: &mut Validation<'_, Self>) {
        for f in &self.schema.fields {
            let Some(value) = self.values.0.get(&f.key) else {
                continue;
            };
            on_cell!(&f.input, c => {
                if let Some(value) = DynSlot::slot_ref(value) {
                    c.validate(v, &f.key, value);
                }
            });
        }
    }
}

/// Widget fn of a kind a stylekit renders: [`show_field`](super::show_field) of its [`FieldWidget`](super::FieldWidget).
pub type DynRender<K, V, Kd> = fn(&mut MineralUi<'_, K>, &mut FieldCtx<'_, V, Kd>) -> egui::Response;

/// Widget fn per [`DynInput`] kind of a stylekit; `None` for a kind it does not render. Kits fill the kinds they
/// have over [`Self::NONE`]: `text: Some(show_field), ..DynTable::NONE`.
#[derive(Debug)]
pub struct DynTable<K> {
    /// [`DynInput::Text`].
    pub text: Option<DynRender<K, String, kind::Text>>,
    /// [`DynInput::Check`].
    pub check: Option<DynRender<K, bool, kind::Check>>,
    /// [`DynInput::Switch`].
    pub switch: Option<DynRender<K, bool, kind::Switch>>,
    /// [`DynInput::Number`].
    pub number: Option<DynRender<K, f64, kind::Number>>,
    /// [`DynInput::Slider`].
    pub slider: Option<DynRender<K, f64, kind::Slider>>,
    /// [`DynInput::Date`].
    pub date: Option<DynRender<K, Option<Date>, kind::Date>>,
    /// [`DynInput::Pick`].
    pub pick: Option<DynRender<K, Option<String>, kind::OptionalPick>>,
    /// [`DynInput::MultiPick`].
    pub multi_pick: Option<DynRender<K, Selection<String>, kind::MultiPick>>,
}

impl<K> DynTable<K> {
    /// No kind rendered.
    pub const NONE: Self = Self {
        text: None,
        check: None,
        switch: None,
        number: None,
        slider: None,
        date: None,
        pick: None,
        multi_pick: None,
    };
}

/// Stylekit that renders [`DynForm`] fields: the kinds in [`Self::WIDGETS`].
pub trait DynWidgets: Sized {
    /// Widget fn per kind; the kit's [`FieldWidget`](super::FieldWidget)s.
    const WIDGETS: DynTable<Self>;
}

fn rendered_by<K: DynWidgets>(input: &DynInput) -> bool {
    let t = &K::WIDGETS;
    match input {
        DynInput::Text(_) => t.text.is_some(),
        DynInput::Check(_) => t.check.is_some(),
        DynInput::Switch(_) => t.switch.is_some(),
        DynInput::Number(_) => t.number.is_some(),
        DynInput::Slider(_) => t.slider.is_some(),
        DynInput::Date(_) => t.date.is_some(),
        DynInput::Pick(_) => t.pick.is_some(),
        DynInput::MultiPick(_) => t.multi_pick.is_some(),
    }
}

impl<K: DynWidgets> FormFields<K> for DynForm<'_> {
    fn field_count(&self) -> usize {
        self.schema.fields.len()
    }

    fn show_index(f: &mut FormUi<'_, '_, K, Self>, index: usize) {
        f.show_dyn(index);
    }
}

impl<K: DynWidgets> FormUi<'_, '_, K, DynForm<'_>> {
    /// Field `key` in the kit widget of its kind; `None` for an unknown key or a kind the kit does not render.
    pub fn field(&mut self, key: &str) -> Option<egui::Response> {
        let index = self.value.schema.fields.iter().position(|f| f.key == key)?;
        self.show_dyn(index)
    }

    fn show_dyn(&mut self, index: usize) -> Option<egui::Response> {
        let schema = self.value.schema;
        let DynField { key, input } = schema.fields.get(index)?;
        self.mark_index(index);
        let path = self
            .prefix
            .as_ref()
            .map_or_else(|| FieldPath::named(key), |p| p.then_named(key));
        let value = self.value.values.0.get_mut(key)?;
        let (pass, ui) = (&mut *self.pass, &mut self.ui);
        let t = &K::WIDGETS;
        let shown = match input {
            DynInput::Text(c) => t
                .text
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Check(c) => t
                .check
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Switch(c) => t
                .switch
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Number(c) => t
                .number
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Slider(c) => t
                .slider
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Date(c) => t
                .date
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::Pick(c) => t
                .pick
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
            DynInput::MultiPick(c) => t
                .multi_pick
                .zip(DynSlot::slot(value))
                .map(|(r, v)| shown(pass.field(ui, &path, &c.spec, v, false, r))),
        };
        let shown = shown.map(|(response, edited, draft)| {
            if edited && let Some(value) = self.value.values.0.get(key) {
                self.edits.extend([DynEdit {
                    key: key.clone(),
                    value: value.clone(),
                }]);
            }
            if let Some(value) = draft {
                self.edits.pending = Some(DynEdit {
                    key: key.clone(),
                    value,
                });
            }
            response
        });
        if shown.is_none() {
            crate::kit::sanitize::report(format_args!(
                "dynamic form field {path:?} is of a kind the kit does not render; check DynSchema::unsupported"
            ));
        }
        shown
    }
}
