use super::{FieldKey, FieldKind, FieldValue, FormModel, KeyName, Label, ListKey, NestedKey, OptionalKey, VariantKey};

/// Walks the declared fields of a form value by index, for a visitor `V`: a UI placing them, a headless pass
/// listing labels. `#[derive(Form)]` implements it for every `V` that visits each field's key.
pub trait VisitFields<V>: FormModel {
    /// Number of declared fields.
    const FIELD_COUNT: usize;

    /// Hands the key of the field declared at `index` to `visitor`; nothing past [`Self::FIELD_COUNT`].
    fn visit_index(visitor: &mut V, index: usize);

    /// Hands every field key to `visitor`, in declaration order.
    fn visit_all(visitor: &mut V) {
        for index in 0..Self::FIELD_COUNT {
            Self::visit_index(visitor, index);
        }
    }
}

/// Visitor of leaf fields `V` of `T` shown as kind `Kd`.
pub trait VisitField<T: FormModel, V: FieldValue, Kd: FieldKind<V>> {
    /// Visits the field `key`.
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>);
}

/// Visitor of nested form values `U` of `T`.
pub trait VisitNested<T: FormModel, U: FormModel> {
    /// Visits the nested value `key`.
    fn visit_nested(&mut self, key: NestedKey<T, U>);
}

/// Visitor of optional nested form values `U` of `T` (`Option<U>`).
pub trait VisitOptional<T: FormModel, U: FormModel> {
    /// Visits the optional value `key`, present or not.
    fn visit_optional(&mut self, key: OptionalKey<T, U>);
}

/// Visitor of section headings of `T` (`#[form(section = ..)]`), visited right before the field that opens the
/// section.
pub trait VisitSection<T: FormModel> {
    /// Section `title` opens at field `key`.
    fn visit_section(&mut self, key: impl KeyName<Owner = T>, title: Label);
}

/// Visitor of lists of form values `U` of `T`.
pub trait VisitList<T: FormModel, U: FormModel> {
    /// Visits the list `key`.
    fn visit_list(&mut self, key: ListKey<T, U>);
}

/// Visitor of payload variants `P` of the enum form value `E`.
pub trait VisitVariant<E: FormModel, P: FormModel> {
    /// Visits the variant `key`, active or not.
    fn visit_variant(&mut self, key: VariantKey<E, P>);
}
