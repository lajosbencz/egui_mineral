use super::{FieldInput, FieldKey, FieldKind, FormModel, ListKey, NestedKey};

/// Walks the declared fields of a form value by index, for a visitor `V`: a UI placing them, a headless pass
/// listing labels. `#[derive(Form)]` implements it for every `V` that visits each field's key.
pub trait VisitFields<V>: FormModel {
    /// Number of declared fields.
    fn field_count(&self) -> usize;

    /// Hands the key of the field declared at `index` to `visitor`; nothing past [`Self::field_count`].
    fn visit_index(visitor: &mut V, index: usize);

    /// Hands every field key to `visitor`, in declaration order.
    fn visit_all(&self, visitor: &mut V) {
        for index in 0..self.field_count() {
            Self::visit_index(visitor, index);
        }
    }
}

/// Visitor of leaf fields `V` of `T` shown as kind `Kd`.
pub trait VisitField<T, V: FieldInput, Kd: FieldKind<V>> {
    /// Visits the field `key`.
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>);
}

/// Visitor of nested form values `U` of `T`.
pub trait VisitNested<T, U> {
    /// Visits the nested value `key`.
    fn visit_nested(&mut self, key: NestedKey<T, U>);
}

/// Visitor of lists of form values `U` of `T`.
pub trait VisitList<T, U> {
    /// Visits the list `key`.
    fn visit_list(&mut self, key: ListKey<T, U>);
}
