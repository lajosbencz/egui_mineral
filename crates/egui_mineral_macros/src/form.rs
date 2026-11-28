use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Data, DeriveInput, Error, Expr, Fields, GenericArgument, Ident, LitStr, PathArguments, Type, spanned::Spanned,
};

use crate::key_salt::kebab;

#[derive(Default)]
struct TypeAttrs {
    root: Option<syn::Path>,
    checks: Vec<Expr>,
    messages: Option<syn::Path>,
    prefix: Option<LitStr>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Leaf,
    Nested,
    List,
}

struct FieldAttrs {
    label: Option<Expr>,
    supporting: Option<Expr>,
    required: bool,
    checks: Vec<Expr>,
    on: Option<Ident>,
    kind: Option<syn::Path>,
    rename: Option<LitStr>,
    skip: bool,
    shape: Shape,
    show_if: Option<Expr>,
    item_key: Option<Expr>,
    enabled_if: Option<Expr>,
    // Kind options forwarded to `FieldSpec` methods: `masked` -> `.masked(true)`, `rows = 3` -> `.rows(3)`.
    options: Vec<(Ident, Expr)>,
}

fn type_attrs(attrs: &[syn::Attribute]) -> syn::Result<TypeAttrs> {
    let mut out = TypeAttrs::default();
    for attr in attrs.iter().filter(|a| a.path().is_ident("form")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("crate") {
                out.root = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("check") {
                out.checks.push(meta.value()?.parse()?);
            } else if meta.path.is_ident("messages") {
                out.messages = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("prefix") {
                out.prefix = Some(meta.value()?.parse()?);
            } else {
                return Err(
                    meta.error("expected `crate = path`, `check = path`, `messages = path` or `prefix = \"..\"`")
                );
            }
            Ok(())
        })?;
    }
    Ok(out)
}

fn field_attrs(attrs: &[syn::Attribute], span: Span) -> syn::Result<FieldAttrs> {
    let mut out = FieldAttrs {
        label: None,
        supporting: None,
        required: false,
        checks: Vec::new(),
        on: None,
        kind: None,
        rename: None,
        skip: false,
        shape: Shape::Leaf,
        show_if: None,
        item_key: None,
        enabled_if: None,
        options: Vec::new(),
    };
    for attr in attrs.iter().filter(|a| a.path().is_ident("form")) {
        attr.parse_nested_meta(|meta| {
            let Some(name) = meta.path.get_ident().cloned() else {
                return Err(meta.error("expected a single identifier"));
            };
            match name.to_string().as_str() {
                "label" => out.label = Some(meta.value()?.parse()?),
                "supporting" => out.supporting = Some(meta.value()?.parse()?),
                "required" => out.required = true,
                "check" => out.checks.push(meta.value()?.parse()?),
                "on" => {
                    let on: Ident = meta.value()?.parse()?;
                    if !["Change", "Blur", "Submit"].contains(&on.to_string().as_str()) {
                        return Err(Error::new(on.span(), "expected `Change`, `Blur` or `Submit`"));
                    }
                    out.on = Some(on);
                }
                "kind" => out.kind = Some(meta.value()?.parse()?),
                "rename" => out.rename = Some(meta.value()?.parse()?),
                "skip" => out.skip = true,
                "nested" => out.shape = Shape::Nested,
                "list" => out.shape = Shape::List,
                "show_if" => out.show_if = Some(meta.value()?.parse()?),
                "key" => out.item_key = Some(meta.value()?.parse()?),
                "enabled_if" => out.enabled_if = Some(meta.value()?.parse()?),
                _ => {
                    let value = if meta.input.peek(syn::Token![=]) {
                        meta.value()?.parse()?
                    } else {
                        syn::parse_quote_spanned!(name.span()=> true)
                    };
                    out.options.push((name, value));
                }
            }
            Ok(())
        })?;
    }
    if out.skip && (out.show_if.is_some() || out.enabled_if.is_some() || out.label.is_some()) {
        return Err(Error::new(
            span,
            "`skip` fields are not shown or checked; drop their other attributes",
        ));
    }
    if out.item_key.is_some() && out.shape != Shape::List {
        return Err(Error::new(span, "`key` keys the items of a `list` field"));
    }
    if out.shape != Shape::Leaf
        && (out.required
            || !out.checks.is_empty()
            || !out.options.is_empty()
            || out.kind.is_some()
            || out.enabled_if.is_some())
    {
        return Err(Error::new(
            span,
            "`nested` and `list` fields take their rules and options from their own type",
        ));
    }
    Ok(out)
}

// `Vec<Item>` -> `Item`.
fn list_item(ty: &Type) -> Option<&Type> {
    let Type::Path(p) = ty else { return None };
    let last = p.path.segments.last()?;
    if last.ident != "Vec" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    }
}

// `start_date` -> `Start date`.
fn humanize(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn shouty(kebab: &str) -> String {
    kebab.replace('-', "_").to_uppercase()
}

// Field of the generated keys struct.
struct Key {
    doc: String,
    ident: Ident,
    ty: TokenStream2,
    init: TokenStream2,
}

// Generated items, collected field by field.
#[derive(Default)]
struct Out {
    keys: Vec<Key>,
    // Keys taken so far.
    names: std::collections::HashSet<String>,
    specs: Vec<TokenStream2>,
    checks: Vec<TokenStream2>,
    // Field index and its `show_index` statements.
    arms: Vec<(usize, TokenStream2)>,
    bounds: Vec<TokenStream2>,
}

struct Ctx<'a> {
    form: TokenStream2,
    // The form type with its generics.
    ty: TokenStream2,
    // Generated bindings, unreachable from user expressions in attributes.
    v: Ident,
    f: Ident,
    s: Ident,
    messages: Option<&'a syn::Path>,
    prefix: String,
}

fn leaf(out: &mut Out, cx: &Ctx<'_>, field: &syn::Field, ident: &Ident, a: &FieldAttrs, key: &str, i: usize) {
    let (form, v, f, s) = (&cx.form, &cx.v, &cx.f, &cx.s);
    let raw = ident.to_string();
    let raw = raw.strip_prefix("r#").unwrap_or(&raw);
    let (fty, ty) = (&field.ty, &cx.ty);
    let doc = format!("Form field `{key}`.");
    let spec_fn = format_ident!("__form_spec_{}", raw);
    // A bare name is a core kind; a path names an app kind.
    let kd = match &a.kind {
        Some(k) if k.get_ident().is_some() => quote!(#form::kind::#k),
        Some(k) => quote!(#k),
        None => quote!(<#fty as #form::FieldInput>::Kind),
    };
    let message = cx.messages.map(|m| {
        let item = Ident::new(&shouty(&format!("{}-{}", cx.prefix, kebab(raw))), ident.span());
        quote!(#m::#item)
    });
    let label = match (&a.label, &message) {
        (Some(l), _) => quote!(#form::Label::from(#l)),
        (None, Some(m)) => quote!(#form::Label::from(#m)),
        (None, None) => {
            let text = humanize(raw);
            quote!(#form::Label::from(#text))
        }
    };
    let supporting = match (&a.supporting, &message) {
        (Some(s), _) => quote!(.supporting(#s)),
        (None, Some(m)) => quote!(.supporting(#form::Label::attribute(#m, "supporting"))),
        (None, None) => quote!(),
    };
    let on = a.on.as_ref().map(|on| quote!(.validate_on(#form::ValidateOn::#on)));
    let disabled = a
        .enabled_if
        .as_ref()
        .map(|e| quote_spanned!(e.span()=> .disabled(!(#e)(self))));
    let options = a
        .options
        .iter()
        .map(|(name, value)| quote_spanned!(name.span()=> .#name(#value)));
    out.specs.push(quote! {
        #[doc(hidden)]
        fn #spec_fn(&self) -> #form::FieldSpec<#fty, #kd> {
            #form::FieldSpec::new(#label) #supporting #on #disabled #(#options)*
        }
    });
    out.keys.push(Key {
        doc,
        ident: ident.clone(),
        ty: quote!(#form::FieldKey<#ty, #fty, #kd>),
        init: quote!(#form::FieldKey::<#ty, #fty, #kd>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident, Self::#spec_fn)),
    });
    let required = a.required.then(|| quote!(.required()));
    let checks = a.checks.iter().map(|c| quote_spanned!(c.span()=> .check(#c)));
    let check = quote!(#v.field(Self::KEYS.#ident) #required #(#checks)*;);
    out.checks.push(match &a.enabled_if {
        Some(e) => quote_spanned!(e.span()=> if (#e)(self) { #check }),
        None => check,
    });
    out.arms.push((i, quote!(#f.show(Self::KEYS.#ident);)));
    out.bounds.push(quote!(__K: #form::FieldWidget<#kd, #fty>));
}

fn field(out: &mut Out, cx: &Ctx<'_>, field: &syn::Field, index: &mut usize) -> syn::Result<()> {
    let Some(ident) = &field.ident else { return Ok(()) };
    let a = field_attrs(&field.attrs, ident.span())?;
    if a.skip {
        return Ok(());
    }
    let (form, v, f, s) = (&cx.form, &cx.v, &cx.f, &cx.s);
    let raw = ident.to_string();
    let raw = raw.strip_prefix("r#").unwrap_or(&raw);
    let key = a.rename.as_ref().map_or_else(|| kebab(raw), LitStr::value);
    if !out.names.insert(key.clone()) {
        return Err(Error::new(
            ident.span(),
            format!("another field is also keyed `{key}`; `rename` one"),
        ));
    }
    let fty = &field.ty;
    let ty = &cx.ty;
    let doc = format!("Form field `{key}`.");
    let i = *index;
    *index = index.saturating_add(1);
    match a.shape {
        Shape::Leaf => leaf(out, cx, field, ident, &a, &key, i),
        Shape::Nested => {
            out.keys.push(Key {
                doc,
                ident: ident.clone(),
                ty: quote!(#form::NestedKey<#ty, #fty>),
                init: quote!(#form::NestedKey::<#ty, #fty>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident)),
            });
            out.checks.push(quote!(#v.nested(Self::KEYS.#ident);));
            out.arms
                .push((i, quote!(#f.nested(Self::KEYS.#ident, |#f| #f.rest());)));
            out.bounds.push(quote!(#fty: #form::FormFields<__K>));
        }
        Shape::List => {
            let item = list_item(fty).ok_or_else(|| Error::new(fty.span(), "`list` fields must be `Vec<Item>`"))?;
            let keyed = a
                .item_key
                .as_ref()
                .map(|k| quote_spanned!(k.span()=> .keyed(|#s| #form::item_salt((#k)(#s)))));
            out.keys.push(Key {
                doc,
                ident: ident.clone(),
                ty: quote!(#form::ListKey<#ty, #item>),
                init: quote!(#form::ListKey::<#ty, #item>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident) #keyed),
            });
            out.checks.push(quote!(#v.each(Self::KEYS.#ident);));
            out.arms
                .push((i, quote!(#f.list(Self::KEYS.#ident, |#f, _| #f.rest());)));
            out.bounds.push(quote!(#item: #form::FormFields<__K>));
        }
    }
    guard(out, &a);
    Ok(())
}

// Adds the field's `show_if` to its key.
fn guard(out: &mut Out, a: &FieldAttrs) {
    let (Some(e), Some(key)) = (&a.show_if, out.keys.last_mut()) else {
        return;
    };
    let init = &key.init;
    key.init = quote_spanned!(e.span()=> #init.show_if(#e));
}

pub(crate) fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let ty = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(ty.span(), "Form can only be derived for structs"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(ty.span(), "Form needs a struct with named fields"));
    };
    let attrs = type_attrs(&input.attrs)?;
    let root = attrs.root.clone().unwrap_or_else(crate::host);
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let cx = Ctx {
        form: quote!(#root::form),
        ty: quote!(#ty #ty_generics),
        v: Ident::new("v", Span::mixed_site()),
        f: Ident::new("f", Span::mixed_site()),
        s: Ident::new("s", Span::mixed_site()),
        messages: attrs.messages.as_ref(),
        prefix: attrs
            .prefix
            .as_ref()
            .map_or_else(|| kebab(&ty.to_string()), LitStr::value),
    };
    let mut out = Out::default();
    let mut index = 0usize;
    for f in &fields.named {
        field(&mut out, &cx, f, &mut index)?;
    }
    let Out {
        keys,
        names: _,
        specs,
        checks,
        arms,
        bounds,
    } = out;
    let (indices, bodies): (Vec<_>, Vec<_>) = arms.into_iter().unzip();
    let (form, v, f) = (&cx.form, &cx.v, &cx.f);
    let type_checks = attrs.checks.iter().map(|c| quote_spanned!(c.span()=> (#c)(self, #v);));
    let keys_ty = format_ident!("{}FormKeys", ty);
    let vis = &input.vis;
    let keys_doc = format!("Form keys of [`{ty}`], one per form field, named as the field; `{ty}::KEYS` holds them.");
    let key_docs = keys.iter().map(|k| &k.doc);
    let key_idents: Vec<_> = keys.iter().map(|k| &k.ident).collect();
    let key_tys = keys.iter().map(|k| &k.ty);
    let key_inits = keys.iter().map(|k| &k.init);
    let generics = &input.generics;
    let mut kit_generics = input.generics.clone();
    kit_generics.params.push(syn::parse_quote!(__K));
    let (kit_impl, _, _) = kit_generics.split_for_impl();
    let predicates = where_clause.map(|w| &w.predicates);
    Ok(quote! {
        #[doc = #keys_doc]
        #vis struct #keys_ty #generics #where_clause {
            #(
                #[doc = #key_docs]
                pub #key_idents: #key_tys,
            )*
            #[doc(hidden)]
            pub __marker: ::core::marker::PhantomData<fn() -> #ty #ty_generics>,
        }

        #[automatically_derived]
        impl #impl_generics #ty #ty_generics #where_clause {
            /// Form keys of the fields.
            #vis const KEYS: #keys_ty #ty_generics = #keys_ty {
                #(#key_idents: #key_inits,)*
                __marker: ::core::marker::PhantomData,
            };
            #(#specs)*
        }

        #[automatically_derived]
        impl #impl_generics #form::FormKeys for #ty #ty_generics #where_clause {
            type Keys = #keys_ty #ty_generics;

            const KEYS: Self::Keys = Self::KEYS;
        }

        #[automatically_derived]
        impl #impl_generics #form::FormModel for #ty #ty_generics #where_clause {
            fn validate(&self, #v: &mut #form::Validation<'_, Self>) {
                #(#checks)*
                #(#type_checks)*
            }
        }

        #[automatically_derived]
        impl #kit_impl #form::FormFields<__K> for #ty #ty_generics
        where
            #(#bounds,)*
            #predicates
        {
            fn field_count(&self) -> usize {
                #index
            }

            fn show_index(#f: &mut #form::FormUi<'_, '_, '_, __K, Self>, index: usize) {
                match index {
                    #(#indices => { #bodies })*
                    _ => {}
                }
            }
        }
    })
}
