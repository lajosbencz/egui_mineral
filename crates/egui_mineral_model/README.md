# egui_mineral_model

[docs.rs](https://docs.rs/egui_mineral_model) | [crates.io](https://crates.io/crates/egui_mineral_model) | [repository](https://github.com/lajosbencz/egui_mineral)

<!-- cargo-rdme start -->

Toolkit-free model layer of [egui_mineral](https://crates.io/crates/egui_mineral): form declarations and
validation (`form`), message ids and locale formatting (`i18n`), id salts and agent keys (`semantic`),
selections (`select`) and numeric ranges (`range`). `egui_mineral` re-exports each module at the same path:
crates that must not depend on a UI toolkit (domain types, servers, tests) declare their forms here, and the UI
renders them.

Features (default on): `icu`, ICU4X locale formatting (else `AsciiFormat`); `fluent`, Fluent
catalogs read by `I18n` (else messages resolve through the app's
`Localizer` only). `default-features = false` keeps a domain crate to form declarations and
validation.

`#[derive(Form)]` keys the fields and checks them; `VisitFields` walks them for any
consumer, here one listing labels:

```rust
use egui_mineral_model::{
    form::{FieldKey, FieldKind, FieldValue, Form, FormModel, MinLength, VisitField, VisitFields},
    i18n::{AsciiFormat, I18n, locale},
};

#[derive(Default, Form)]
struct Signup {
    #[form(required)]
    name: String,
    #[form(label = "Password", check = MinLength(8))]
    secret: String,
}

struct Labels<'a, T> {
    value: &'a T,
    i18n: &'a I18n,
    out: Vec<String>,
}

impl<T: FormModel<Context = ()>, V: FieldValue, Kd: FieldKind<V>> VisitField<T, V, Kd> for Labels<'_, T> {
    fn visit_field(&mut self, key: FieldKey<T, V, Kd>) {
        self.out.push(key.spec(self.value, &()).label().text(self.i18n));
    }
}

let i18n = I18n::with_format(locale!("en-US"), AsciiFormat::default(), &[])?;
let value = Signup::default();
let mut labels = Labels { value: &value, i18n: &i18n, out: Vec::new() };
Signup::visit_all(&mut labels);
assert_eq!(labels.out, ["Name", "Password"]);

let report = value.report(&*i18n.format());
assert_eq!(report.first_invalid(), Some(&Signup::KEYS.name.into()));
```

<!-- cargo-rdme end -->

License: [GPL-3.0-or-later](https://github.com/lajosbencz/egui_mineral/blob/master/LICENSE)
