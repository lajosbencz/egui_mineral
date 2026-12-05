use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Data, DeriveInput, Error, Expr, Fields, GenericArgument, Ident, LitStr, PathArguments, Type, spanned::Spanned,
};

use crate::{key_salt::kebab, messages::pascal};

#[derive(Default)]
struct TypeAttrs {
    root: Option<syn::Path>,
    checks: Vec<Expr>,
    messages: Option<syn::Path>,
    prefix: Option<LitStr>,
    ids: Option<IdPattern>,
    help_ids: Option<IdPattern>,
    context: Option<Type>,
    // `edit(..)`: attributes of the generated `<Type>Edit`.
    edit: Vec<syn::Meta>,
    // `defaults(..)`: `FieldSpec` setters every leaf field starts with; `on` holds a `ValidateOn` variant.
    defaults: Vec<(Ident, Option<Expr>)>,
}

// Message id template of `ids`/`help_ids`: literal text and placeholders.
#[derive(Clone)]
struct IdPattern(Vec<Piece>);

#[derive(Clone)]
enum Piece {
    Text(String),
    // `{type}`, `{field}`: as written.
    Raw(Name),
    // `{Type}`, `{Field}`.
    Pascal(Name),
    // `{type-kebab}`, `{field-kebab}`.
    Kebab(Name),
}

#[derive(Clone, Copy)]
enum Name {
    Type,
    Field,
}

impl IdPattern {
    fn parse(lit: &LitStr) -> syn::Result<Self> {
        let text = lit.value();
        let mut pieces = Vec::new();
        let mut rest = text.as_str();
        while let Some(open) = rest.find(['{', '}']) {
            let (head, tail) = rest.split_at(open);
            if !head.is_empty() {
                pieces.push(Piece::Text(head.to_owned()));
            }
            let close = tail
                .strip_prefix('{')
                .and_then(|t| t.find('}'))
                .ok_or_else(|| Error::new(lit.span(), "unbalanced `{` or `}` in the id pattern"))?;
            let name = tail.get(1..=close).unwrap_or_default();
            pieces.push(match name {
                "type" => Piece::Raw(Name::Type),
                "field" => Piece::Raw(Name::Field),
                "Type" => Piece::Pascal(Name::Type),
                "Field" => Piece::Pascal(Name::Field),
                "type-kebab" => Piece::Kebab(Name::Type),
                "field-kebab" => Piece::Kebab(Name::Field),
                other => {
                    return Err(Error::new(
                        lit.span(),
                        format!(
                            "unknown placeholder `{{{other}}}`: expected `{{type}}`, `{{field}}`, `{{Type}}`, `{{Field}}`, \
                             `{{type-kebab}}` or `{{field-kebab}}`"
                        ),
                    ));
                }
            });
            rest = tail.get(close.saturating_add(2)..).unwrap_or_default();
        }
        if !rest.is_empty() {
            pieces.push(Piece::Text(rest.to_owned()));
        }
        if !pieces.iter().any(|p| {
            matches!(
                p,
                Piece::Raw(Name::Field) | Piece::Pascal(Name::Field) | Piece::Kebab(Name::Field)
            )
        }) {
            return Err(Error::new(
                lit.span(),
                "the id pattern needs a field placeholder: every field would share one id",
            ));
        }
        Ok(Self(pieces))
    }

    fn id(&self, ty: &str, field: &str) -> String {
        self.0
            .iter()
            .map(|p| {
                let name = |n: &Name| match n {
                    Name::Type => ty,
                    Name::Field => field,
                };
                match p {
                    Piece::Text(t) => t.clone(),
                    Piece::Raw(n) => name(n).to_owned(),
                    Piece::Pascal(n) => pascal(name(n)),
                    Piece::Kebab(n) => kebab(name(n)),
                }
            })
            .collect()
    }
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
    // `message = "id"`, `supporting_message = "id"`: `Label::Message` shorthands.
    message: Option<LitStr>,
    supporting_message: Option<LitStr>,
    required: bool,
    checks: Vec<Expr>,
    on: Option<Ident>,
    kind: Option<syn::Path>,
    rename: Option<LitStr>,
    skip: bool,
    shape: Shape,
    show_if: Option<Expr>,
    item_key: Option<Expr>,
    sort_by: Option<Expr>,
    enabled_if: Option<Expr>,
    section: Option<Expr>,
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
            } else if meta.path.is_ident("ids") {
                out.ids = Some(IdPattern::parse(&meta.value()?.parse()?)?);
            } else if meta.path.is_ident("help_ids") {
                out.help_ids = Some(IdPattern::parse(&meta.value()?.parse()?)?);
            } else if meta.path.is_ident("context") {
                out.context = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("defaults") {
                meta.parse_nested_meta(|d| {
                    let Some(name) = d.path.get_ident().cloned() else {
                        return Err(d.error("expected a single identifier"));
                    };
                    let value = if name == "on" {
                        let on: Ident = d.value()?.parse()?;
                        if !["Change", "Blur", "Submit"].contains(&on.to_string().as_str()) {
                            return Err(Error::new(on.span(), "expected `Change`, `Blur` or `Submit`"));
                        }
                        Some(syn::parse_quote!(#on))
                    } else if d.input.peek(syn::Token![=]) {
                        Some(d.value()?.parse()?)
                    } else {
                        None
                    };
                    out.defaults.push((name, value));
                    Ok(())
                })?;
            } else if meta.path.is_ident("edit") {
                let content;
                syn::parenthesized!(content in meta.input);
                out.edit
                    .extend(content.parse_terminated(<syn::Meta as syn::parse::Parse>::parse, syn::Token![,])?);
            } else {
                return Err(meta.error(
                    "expected `crate = path`, `check = path`, `messages = path`, `prefix = \"..\"`, `ids = \"..\"`, \
                     `help_ids = \"..\"`, `context = Type`, `defaults(option, ..)` or `edit(attr, ..)`",
                ));
            }
            Ok(())
        })?;
    }
    if let (Some(m), true) = (&out.messages, out.ids.is_some() || out.help_ids.is_some()) {
        return Err(Error::new(
            m.span(),
            "`messages` and `ids`/`help_ids` both name the labels; use one",
        ));
    }
    Ok(out)
}

fn field_attrs(attrs: &[syn::Attribute], span: Span) -> syn::Result<FieldAttrs> {
    let mut out = FieldAttrs {
        label: None,
        supporting: None,
        message: None,
        supporting_message: None,
        required: false,
        checks: Vec::new(),
        on: None,
        kind: None,
        rename: None,
        skip: false,
        shape: Shape::Leaf,
        show_if: None,
        item_key: None,
        sort_by: None,
        enabled_if: None,
        section: None,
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
                "message" => out.message = Some(meta.value()?.parse()?),
                "supporting_message" => out.supporting_message = Some(meta.value()?.parse()?),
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
                "sort_by" => out.sort_by = Some(meta.value()?.parse()?),
                "enabled_if" => out.enabled_if = Some(meta.value()?.parse()?),
                "section" => out.section = Some(meta.value()?.parse()?),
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
    if out.label.is_some() && out.message.is_some() || out.supporting.is_some() && out.supporting_message.is_some() {
        return Err(Error::new(
            span,
            "`label` and `message` (`supporting` and `supporting_message`) both name the text; use one",
        ));
    }
    let labelled = out.label.is_some() || out.message.is_some();
    if out.skip && (out.show_if.is_some() || out.enabled_if.is_some() || labelled || out.section.is_some()) {
        return Err(Error::new(
            span,
            "`skip` fields are not shown or checked; drop their other attributes",
        ));
    }
    if out.item_key.is_some() && out.shape != Shape::List {
        return Err(Error::new(span, "`key` keys the items of a `list` field"));
    }
    if out.sort_by.is_some() && out.shape != Shape::List {
        return Err(Error::new(span, "`sort_by` orders the items of a `list` field"));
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

// Last path segment of `ty`, e.g. `Option` for `std::option::Option<T>`.
fn outer_type(ty: &Type) -> Option<&'static str> {
    let Type::Path(p) = ty else { return None };
    let last = p.path.segments.last()?;
    ["Option", "Selection"].into_iter().find(|n| last.ident == n)
}

// `Vec<Item>` -> `Item`.
fn list_item(ty: &Type) -> Option<&Type> {
    generic_arg(ty, "Vec")
}

// `U` of `Option<U>`.
fn option_inner(ty: &Type) -> Option<&Type> {
    generic_arg(ty, "Option")
}

fn generic_arg<'t>(ty: &'t Type, outer: &str) -> Option<&'t Type> {
    let Type::Path(p) = ty else { return None };
    let last = p.path.segments.last()?;
    if last.ident != outer {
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
    // Field index and its `visit_index` statements.
    arms: Vec<(usize, TokenStream2)>,
    bounds: Vec<TokenStream2>,
    // A field opens a section: visitors need `VisitSection`.
    sectioned: bool,
    edits: Vec<EditArm>,
}

// Variant of the generated `<Type>Edit`, its `FormModel::apply` and `FormModel::edit_path_under` match arms.
struct EditArm {
    doc: String,
    variant: Ident,
    payload: Option<TokenStream2>,
    apply: TokenStream2,
    path: TokenStream2,
    // `FormModel::conform` statement pushing its edits to `conformed()`.
    conform: TokenStream2,
}

// `edit_path_under`'s prefix parameter.
fn prefix_ident() -> Ident {
    Ident::new("prefix", Span::mixed_site())
}

// `FormModel::conform`'s context parameter and the edits it returns.
fn conform_idents() -> (Ident, Ident) {
    (
        Ident::new("context", Span::mixed_site()),
        Ident::new("conformed", Span::mixed_site()),
    )
}

struct Ctx<'a> {
    form: TokenStream2,
    // `defaults(..)` setters, before each field's own.
    defaults: &'a [(Ident, Option<Expr>)],
    // `<Type>Edit`.
    edit: Ident,
    // The form type with its generics.
    ty: TokenStream2,
    // Generated bindings, unreachable from user expressions in attributes.
    v: Ident,
    f: Ident,
    s: Ident,
    // `#[form(context = ..)]`: conditions take `(&Self, &Context)`.
    context: Option<&'a Type>,
    messages: Option<&'a syn::Path>,
    prefix: String,
    type_name: String,
    ids: Option<&'a IdPattern>,
    help_ids: Option<&'a IdPattern>,
}

// `Action` fields, by kind or by type name: their edit variant is a unit.
fn is_action(ty: &Type, kind: Option<&syn::Path>) -> bool {
    let last = |p: &syn::Path| {
        p.segments
            .last()
            .is_some_and(|s| s.ident == "Action" && s.arguments.is_none())
    };
    kind.map_or_else(
        || matches!(ty, Type::Path(t) if t.qself.is_none() && last(&t.path)),
        last,
    )
}

// `FieldSpec` setters of the type's `defaults(..)`.
fn spec_defaults(form: &TokenStream2, defaults: &[(Ident, Option<Expr>)]) -> Vec<TokenStream2> {
    defaults
        .iter()
        .map(|(name, value)| match value {
            Some(on) if name == "on" => quote_spanned!(name.span()=> .validate_on(#form::ValidateOn::#on)),
            Some(value) => quote_spanned!(name.span()=> .#name(#value)),
            None => quote_spanned!(name.span()=> .#name(true)),
        })
        .collect()
}

// Returns whether the field is an `Action`.
fn leaf(out: &mut Out, cx: &Ctx<'_>, field: &syn::Field, ident: &Ident, a: &FieldAttrs, key: &str, i: usize) -> bool {
    let (form, v, f, s) = (&cx.form, &cx.v, &cx.f, &cx.s);
    let (edit_ty, variant) = (&cx.edit, edit_variant(ident));
    let action = is_action(&field.ty, a.kind.as_ref());
    let edit = if action {
        quote!(|_| #edit_ty::#variant)
    } else {
        quote!(|#s| #edit_ty::#variant(#s))
    };
    let raw = ident.to_string();
    let raw = raw.strip_prefix("r#").unwrap_or(&raw);
    let (fty, ty) = (&field.ty, &cx.ty);
    let doc = format!("Form field `{key}`.");
    let spec_fn = format_ident!("__form_spec_{}", raw);
    // A bare name is a core kind; a path names an app kind. `choices` makes any value a pick.
    let picked = a.options.iter().any(|(name, _)| name == "choices");
    let kd = match &a.kind {
        Some(k) if k.get_ident().is_some_and(|k| BUILTIN_KINDS.iter().any(|b| k == b)) => quote!(#form::kind::#k),
        Some(k) => quote!(#k),
        None if picked && outer_type(fty) == Some("Option") => quote!(#form::kind::OptionalPick),
        None if picked && outer_type(fty) != Some("Selection") => quote!(#form::kind::Pick),
        None => quote!(<#fty as #form::FieldInput>::Kind),
    };
    let message = cx.messages.map(|m| {
        let item = Ident::new(&shouty(&format!("{}-{}", cx.prefix, kebab(raw))), ident.span());
        quote!(#m::#item)
    });
    let id_of = |p: &IdPattern| LitStr::new(&p.id(&cx.type_name, raw), ident.span());
    let label = match (&a.label, cx.ids, &message) {
        _ if a.message.is_some() => {
            let id = &a.message;
            quote!(#form::Label::Message(#id))
        }
        (Some(l), ..) => quote!(#form::Label::from(#l)),
        (None, Some(p), _) => {
            let id = id_of(p);
            quote!(#form::Label::Message(#id))
        }
        (None, None, Some(m)) => quote!(#form::Label::from(#m)),
        (None, None, None) => {
            let text = humanize(raw);
            quote!(#form::Label::from(#text))
        }
    };
    let supporting = match (&a.supporting, cx.help_ids, &message) {
        _ if a.supporting_message.is_some() => {
            let id = &a.supporting_message;
            quote!(.supporting(#form::Label::Message(#id)))
        }
        (Some(s), ..) => quote!(.supporting(#s)),
        (None, Some(p), _) => {
            let id = id_of(p);
            quote!(.supporting(#form::Label::Message(#id)))
        }
        (None, None, Some(m)) => quote!(.supporting(#form::Label::attribute(#m, "supporting"))),
        (None, None, None) => quote!(),
    };
    let on = a.on.as_ref().map(|on| quote!(.validate_on(#form::ValidateOn::#on)));
    let defaults = spec_defaults(form, cx.defaults);
    let options = a
        .options
        .iter()
        .map(|(name, value)| quote_spanned!(name.span()=> .#name(#value)));
    // With a context, spec expressions see it as `context`.
    let (context_param, spec) = match cx.context {
        Some(cty) => {
            let context = Ident::new("context", Span::call_site());
            (quote!(, #context: &#cty), quote!(spec_in_context(Self::#spec_fn)))
        }
        None => (quote!(), quote!(spec_with(Self::#spec_fn))),
    };
    let disabled = a
        .enabled_if
        .as_ref()
        .map(|e| quote_spanned!(e.span()=> .disabled(!{ #e })));
    out.specs.push(quote! {
        #[doc(hidden)]
        fn #spec_fn(&self #context_param) -> #form::FieldSpec<#fty, #kd> {
            #form::FieldSpec::new(#label) #(#defaults)* #supporting #on #disabled #(#options)*
        }
    });
    out.keys.push(Key {
        doc,
        ident: ident.clone(),
        ty: quote!(#form::FieldKey<#ty, #fty, #kd>),
        init: quote!(#form::FieldKey::<#ty, #fty, #kd>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident).#spec.with_edit(#edit)),
    });
    let required = a.required.then(|| quote!(.required()));
    let checks = a.checks.iter().map(|c| quote_spanned!(c.span()=> .check(#c)));
    let check = quote!(#v.field(Self::KEYS.#ident) #required #(#checks)*;);
    out.checks.push(match &a.enabled_if {
        Some(e) => {
            let holds = cx.validated(e);
            quote_spanned!(e.span()=> if #holds { #check })
        }
        None => check,
    });
    out.arms
        .push((i, quote!(#form::VisitField::visit_field(#f, Self::KEYS.#ident);)));
    out.bounds.push(quote!(__V: #form::VisitField<#ty, #fty, #kd>));
    action
}

// Key, check, edit arm and visit arm of a nested, optional or list field: `(index, Validation method, visitor
// trait, visitor method, inner type)`.
fn composite(
    out: &mut Out,
    key: Key,
    (i, check, visitor, visit, inner): (usize, TokenStream2, TokenStream2, TokenStream2, &Type),
    edit: EditArm,
    cx: &Ctx<'_>,
) {
    let (form, v, f, ty, ident) = (&cx.form, &cx.v, &cx.f, &cx.ty, &key.ident);
    out.checks.push(quote!(#v.#check(Self::KEYS.#ident);));
    out.arms
        .push((i, quote!(#form::#visitor::#visit(#f, Self::KEYS.#ident);)));
    out.bounds.push(quote!(__V: #form::#visitor<#ty, #inner>));
    out.keys.push(key);
    out.edits.push(edit);
}

// `main_item` -> `MainItem`.
fn edit_variant(ident: &Ident) -> Ident {
    let raw = ident.to_string();
    format_ident!("{}", pascal(&kebab(raw.trim_start_matches("r#"))), span = ident.span())
}

fn field(out: &mut Out, cx: &Ctx<'_>, field: &syn::Field, index: &mut usize) -> syn::Result<()> {
    let Some(ident) = &field.ident else { return Ok(()) };
    let a = field_attrs(&field.attrs, ident.span())?;
    if a.skip {
        return Ok(());
    }
    let (form, s) = (&cx.form, &cx.s);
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
    let (edit, variant) = (&cx.edit, edit_variant(ident));
    let wrap = quote!(|#s| #edit::#variant(#s));
    match a.shape {
        Shape::Leaf => {
            let action = leaf(out, cx, field, ident, &a, &key, i);
            out.edits.push(leaf_edit(cx, ident, fty, &key, action));
        }
        Shape::Nested if let Some(inner) = option_inner(fty) => composite(
            out,
            Key {
                doc,
                ident: ident.clone(),
                ty: quote!(#form::OptionalKey<#ty, #inner>),
                init: quote!(#form::OptionalKey::<#ty, #inner>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident).with_edit(#wrap)),
            },
            (
                i,
                quote!(optional),
                quote!(VisitOptional),
                quote!(visit_optional),
                inner,
            ),
            composite_edit(cx, ident, &key, Composite::Optional(inner)),
            cx,
        ),
        Shape::Nested => composite(
            out,
            Key {
                doc,
                ident: ident.clone(),
                ty: quote!(#form::NestedKey<#ty, #fty>),
                init: quote!(#form::NestedKey::<#ty, #fty>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident).with_edit(#wrap)),
            },
            (i, quote!(nested), quote!(VisitNested), quote!(visit_nested), fty),
            composite_edit(cx, ident, &key, Composite::Nested(fty)),
            cx,
        ),
        Shape::List => {
            let item = list_item(fty).ok_or_else(|| Error::new(fty.span(), "`list` fields must be `Vec<Item>`"))?;
            let keyed = a
                .item_key
                .as_ref()
                .map(|k| quote_spanned!(k.span()=> .keyed(|#s| #form::item_salt((#k)(#s)))));
            let sorted = a.sort_by.as_ref().map(|c| quote_spanned!(c.span()=> .sorted_by(#c)));
            composite(
                out,
                Key {
                    doc,
                    ident: ident.clone(),
                    ty: quote!(#form::ListKey<#ty, #item>),
                    init: quote!(#form::ListKey::<#ty, #item>::new(#key, #i, |#s| &#s.#ident, |#s| &mut #s.#ident) #keyed #sorted .with_edit(#wrap)),
                },
                (i, quote!(each), quote!(VisitList), quote!(visit_list), item),
                composite_edit(cx, ident, &key, Composite::List(item)),
                cx,
            );
        }
    }
    guard(out, cx, &a, ident);
    section(out, cx, &a, ident);
    Ok(())
}

// `<Type>Edit` variant of a nested, optional or list field.
#[derive(Clone, Copy)]
enum Composite<'t> {
    Optional(&'t Type),
    Nested(&'t Type),
    List(&'t Type),
}

fn composite_edit(cx: &Ctx<'_>, ident: &Ident, key: &str, shape: Composite<'_>) -> EditArm {
    let (form, s, edit, variant) = (&cx.form, &cx.s, &cx.edit, edit_variant(ident));
    let e = Ident::new("e", Span::mixed_site());
    let (prefix, here) = (prefix_ident(), Ident::new("here", Span::mixed_site()));
    let (cxt, conformed) = conform_idents();
    match shape {
        Composite::Optional(inner) => EditArm {
            doc: format!("`{key}` set or cleared, or an edit inside it."),
            apply: quote!(#edit::#variant(#e) => #e.apply(&mut self.#ident).map(#edit::#variant)),
            path: quote!(#edit::#variant(#e) => {
                let #here = #form::FieldPath::under(#prefix, #key);
                match (#e, &self.#ident) {
                    (#form::OptionEdit::Inner(#e), ::core::option::Option::Some(#s)) =>
                        #form::FormModel::edit_path_under(#s, #e, ::core::option::Option::Some(&#here)),
                    _ => #here,
                }
            }),
            conform: quote!(if let ::core::option::Option::Some(#s) = &mut self.#ident {
                #conformed.extend(
                    #form::FormModel::conform(#s, Self::KEYS.#ident.context(#cxt))
                        .into_iter()
                        .map(|#e| #edit::#variant(#form::OptionEdit::Inner(#e))),
                );
            }),
            variant,
            payload: Some(quote!(#form::OptionEdit<#inner>)),
        },
        Composite::Nested(fty) => EditArm {
            doc: format!("Edit inside `{key}`."),
            apply: quote!(#edit::#variant(#e) =>
                    #form::FormModel::apply(&mut self.#ident, #e).map(#edit::#variant)),
            path: quote!(#edit::#variant(#e) => #form::FormModel::edit_path_under(
                &self.#ident, #e, ::core::option::Option::Some(&#form::FieldPath::under(#prefix, #key)),
            )),
            conform: quote!(#conformed.extend(
                    #form::FormModel::conform(&mut self.#ident, Self::KEYS.#ident.context(#cxt))
                        .into_iter()
                        .map(#edit::#variant),
                );),
            variant,
            payload: Some(quote!(<#fty as #form::FormModel>::Edit)),
        },
        Composite::List(item) => EditArm {
            doc: format!("Change of list `{key}` or of one of its items."),
            apply: quote!(#edit::#variant(#e) => #e.apply(&mut self.#ident).map(#edit::#variant)),
            path: quote!(#edit::#variant(#e) => {
                let #here = #form::FieldPath::under(#prefix, #key);
                match #e {
                    #form::ListEdit::Item { index, edit } => match self.#ident.get(*index) {
                        ::core::option::Option::Some(#s) => #form::FormModel::edit_path_under(
                            #s,
                            edit,
                            ::core::option::Option::Some(&Self::KEYS.#ident.item_under(&#here, *index, #s)),
                        ),
                        ::core::option::Option::None => #here,
                    },
                    _ => #here,
                }
            }),
            conform: quote!(for (index, #s) in self.#ident.iter_mut().enumerate() {
                #conformed.extend(
                    #form::FormModel::conform(#s, Self::KEYS.#ident.context(#cxt))
                        .into_iter()
                        .map(|edit| #edit::#variant(#form::ListEdit::Item { index, edit })),
                );
            }),
            variant,
            payload: Some(quote!(#form::ListEdit<#item>)),
        },
    }
}

// Edit variant of a leaf field: its new value, a unit for an `Action`.
fn leaf_edit(cx: &Ctx<'_>, ident: &Ident, fty: &Type, key: &str, action: bool) -> EditArm {
    let (edit, variant) = (&cx.edit, edit_variant(ident));
    let e = Ident::new("e", Span::mixed_site());
    let (form, prefix) = (&cx.form, prefix_ident());
    let path = quote!(#form::FieldPath::under(#prefix, #key));
    let path = if action {
        quote!(#edit::#variant => #path)
    } else {
        quote!(#edit::#variant(_) => #path)
    };
    let (cxt, out) = conform_idents();
    let conform = if action {
        quote!()
    } else {
        quote!(if Self::KEYS.#ident.conform(self, #cxt) {
            #out.extend(Self::KEYS.#ident.edit(::core::clone::Clone::clone(&self.#ident)));
        })
    };
    let apply = if action {
        quote!(#edit::#variant => ::core::option::Option::None)
    } else {
        quote!(#edit::#variant(#e) => ::core::option::Option::Some(
            #edit::#variant(::core::mem::replace(&mut self.#ident, #e))
        ))
    };
    EditArm {
        doc: format!("Field `{key}` changed to the value, or clicked."),
        payload: (!action).then(|| quote!(#fty)),
        variant,
        apply,
        path,
        conform,
    }
}

// `#[form(section = ..)]`: the heading visited before the field.
fn section(out: &mut Out, cx: &Ctx<'_>, a: &FieldAttrs, ident: &Ident) {
    let (form, f, ty) = (&cx.form, &cx.f, &cx.ty);
    if let Some(title) = &a.section {
        if let Some((_, body)) = out.arms.last_mut() {
            *body = quote_spanned!(title.span()=>
                #form::VisitSection::visit_section(#f, Self::KEYS.#ident, #form::Label::from(#title));
                #body
            );
        }
        if !out.sectioned {
            out.sectioned = true;
            out.bounds.push(quote!(__V: #form::VisitSection<#ty>));
        }
    }
}

// Kinds `kind = Name` resolves in the model's `kind` module; other names are app paths.
const BUILTIN_KINDS: [&str; 11] = [
    "Action",
    "Steps",
    "OptionalPick",
    "Text",
    "Check",
    "Switch",
    "Pick",
    "MultiPick",
    "Date",
    "Number",
    "Slider",
];

// Adds the field's `show_if` to its key, through a method holding the expression with `self` and `context`.
fn guard(out: &mut Out, cx: &Ctx<'_>, a: &FieldAttrs, ident: &Ident) {
    let (Some(e), Some(key)) = (&a.show_if, out.keys.last_mut()) else {
        return;
    };
    let method = format_ident!("__show_if_{}", ident.to_string().trim_start_matches("r#"));
    let init = &key.init;
    key.init = if let Some(cty) = cx.context {
        let context = Ident::new("context", Span::call_site());
        out.specs.push(quote_spanned!(e.span()=>
            #[doc(hidden)]
            #[allow(clippy::unused_self)]
            fn #method(&self, #context: &#cty) -> bool { #e }
        ));
        quote_spanned!(e.span()=> #init.show_if_in_context(Self::#method))
    } else {
        out.specs.push(quote_spanned!(e.span()=>
            #[doc(hidden)]
            #[allow(clippy::unused_self)]
            fn #method(&self) -> bool { #e }
        ));
        quote_spanned!(e.span()=> #init.show_if(Self::#method))
    };
}

impl Ctx<'_> {
    // Condition `e` inside `validate`, with `self` and the `Validation` context as `context`.
    fn validated(&self, e: &Expr) -> TokenStream2 {
        let v = &self.v;
        self.context.map_or_else(
            || quote_spanned!(e.span()=> #e),
            |cx| {
                let context = Ident::new("context", Span::call_site());
                quote_spanned!(e.span()=> {
                    let #context: &#cx = #v.context();
                    #e
                })
            },
        )
    }
}

pub(crate) fn expand(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let ty = &input.ident;
    let attrs = type_attrs(&input.attrs)?;
    let root = attrs.root.clone().unwrap_or_else(crate::model_host);
    let data = match &input.data {
        Data::Struct(data) => data,
        Data::Enum(data) => return expand_enum(input, data, &attrs, &root),
        Data::Union(_) => return Err(Error::new(ty.span(), "Form is derived for structs and enums")),
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(ty.span(), "Form needs a struct with named fields"));
    };
    let ty_generics = input.generics.split_for_impl().1;
    let cx = Ctx {
        form: quote!(#root::form),
        defaults: &attrs.defaults,
        edit: format_ident!("{}Edit", ty),
        ty: quote!(#ty #ty_generics),
        v: Ident::new("v", Span::mixed_site()),
        f: Ident::new("f", Span::mixed_site()),
        s: Ident::new("s", Span::mixed_site()),
        context: attrs.context.as_ref(),
        messages: attrs.messages.as_ref(),
        type_name: ty.to_string().trim_start_matches("r#").to_owned(),
        ids: attrs.ids.as_ref(),
        help_ids: attrs.help_ids.as_ref(),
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
    let (indices, bodies): (Vec<_>, Vec<_>) = out.arms.into_iter().unzip();
    let v = &cx.v;
    let checks = out.checks;
    let shared = Shared {
        input,
        form: &cx.form,
        v,
        f: &cx.f,
        attrs: &attrs,
    };
    let keys_doc = format!("Form keys of [`{ty}`], one per form field, named as the field; `{ty}::KEYS` holds them.");
    let keys = shared.keys(&keys_doc, &out.keys, &out.specs);
    let model = shared.model(&quote!(#(#checks)*), &out.edits);
    let visit = shared.visit(&out.bounds, index, &indices, &bodies);
    Ok(quote!(#keys #model #visit))
}

// Items struct and enum forms both generate.
struct Shared<'a> {
    input: &'a DeriveInput,
    form: &'a TokenStream2,
    v: &'a Ident,
    f: &'a Ident,
    attrs: &'a TypeAttrs,
}

impl Shared<'_> {
    // `<Type>FormKeys`, `T::KEYS` with the inherent `items`, and the `FormKeys` impl.
    fn keys(&self, doc: &str, keys: &[Key], items: &[TokenStream2]) -> TokenStream2 {
        let (input, form) = (self.input, self.form);
        let (ty, vis, generics) = (&input.ident, &input.vis, &input.generics);
        let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
        let keys_ty = format_ident!("{}FormKeys", ty);
        let docs = keys.iter().map(|k| &k.doc);
        let idents: Vec<_> = keys.iter().map(|k| &k.ident).collect();
        let tys = keys.iter().map(|k| &k.ty);
        let inits = keys.iter().map(|k| &k.init);
        quote! {
            #[doc = #doc]
            #vis struct #keys_ty #generics #where_clause {
                #(
                    #[doc = #docs]
                    pub #idents: #tys,
                )*
                #[doc(hidden)]
                pub __marker: ::core::marker::PhantomData<fn() -> #ty #ty_generics>,
            }

            #[automatically_derived]
            impl #impl_generics #ty #ty_generics #where_clause {
                /// Form keys of the fields.
                #vis const KEYS: #keys_ty #ty_generics = #keys_ty {
                    #(#idents: #inits,)*
                    __marker: ::core::marker::PhantomData,
                };
                #(#items)*
            }

            #[automatically_derived]
            impl #impl_generics #form::FormKeys for #ty #ty_generics #where_clause {
                type Keys = #keys_ty #ty_generics;

                const KEYS: Self::Keys = Self::KEYS;
            }
        }
    }

    // `<Type>Edit`, and the `FormModel` impl: `checks`, then the type's `check` rules.
    fn model(&self, checks: &TokenStream2, edits: &[EditArm]) -> TokenStream2 {
        let (input, form, v) = (self.input, self.form, self.v);
        let ty = &input.ident;
        let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
        let (vis, generics) = (&input.vis, &input.generics);
        let edit_ty = format_ident!("{}Edit", ty);
        let edit_doc = format!("Typed edit of [`{ty}`] as its form reports it, one variant per form field.");
        let variants = edits.iter().map(|e| {
            let (doc, var) = (&e.doc, &e.variant);
            e.payload
                .as_ref()
                .map_or_else(|| quote!(#[doc = #doc] #var), |p| quote!(#[doc = #doc] #var(#p)))
        });
        // Generic params need a use; the variant is uninhabited, so matches by value skip it.
        let marker = (!generics.params.is_empty()).then(|| {
            quote!(#[doc(hidden)] __Marker(::core::convert::Infallible, ::core::marker::PhantomData<fn() -> #ty #ty_generics>),)
        });
        let marker_arm = (!generics.params.is_empty()).then(|| quote!(#edit_ty::__Marker(never, _) => match never {},));
        let applies = edits.iter().map(|e| &e.apply);
        let paths = edits.iter().map(|e| &e.path);
        let prefix = prefix_ident();
        let conforms = edits.iter().map(|e| &e.conform);
        let (cxt, out) = conform_idents();
        let marker_path =
            (!generics.params.is_empty()).then(|| quote!(#edit_ty::__Marker(never, _) => match *never {},));
        // No fields: `<Type>Edit` is uninhabited.
        let path_body = if edits.is_empty() && generics.params.is_empty() {
            quote!(let _ = #prefix; match *edit {})
        } else {
            quote!(match edit { #(#paths,)* #marker_path })
        };
        let context = self.attrs.context.as_ref().map_or_else(|| quote!(()), |t| quote!(#t));
        let type_checks = self
            .attrs
            .checks
            .iter()
            .map(|c| quote_spanned!(c.span()=> (#c)(self, #v);));
        let edit_attrs = &self.attrs.edit;
        quote! {
            #[automatically_derived]
            #[doc = #edit_doc]
            #[derive(Clone, Debug, PartialEq)]
            #(#[#edit_attrs])*
            #vis enum #edit_ty #generics #where_clause {
                #(#variants,)*
                #marker
            }

            #[automatically_derived]
            impl #impl_generics #form::FormModel for #ty #ty_generics #where_clause {
                type Context = #context;
                type Edit = #edit_ty #ty_generics;

                fn validate(&self, #v: &mut #form::Validation<'_, Self>) {
                    #checks
                    #(#type_checks)*
                }

                fn apply(&mut self, edit: Self::Edit) -> ::core::option::Option<Self::Edit> {
                    match edit {
                        #(#applies,)*
                        #marker_arm
                    }
                }

                fn edit_path_under(
                    &self,
                    edit: &Self::Edit,
                    #prefix: ::core::option::Option<&#form::FieldPath>,
                ) -> #form::FieldPath {
                    #path_body
                }

                #[allow(unused_mut, unused_variables)]
                fn conform(&mut self, #cxt: &Self::Context) -> ::std::vec::Vec<Self::Edit> {
                    let mut #out = ::std::vec::Vec::new();
                    #(#conforms)*
                    #out
                }

            }
        }
    }

    // `VisitFields` impl over every visitor `__V` meeting `bounds`.
    fn visit(&self, bounds: &[TokenStream2], count: usize, indices: &[usize], bodies: &[TokenStream2]) -> TokenStream2 {
        let (input, form, f) = (self.input, self.form, self.f);
        let ty = &input.ident;
        let (_, ty_generics, where_clause) = input.generics.split_for_impl();
        let mut visit_generics = input.generics.clone();
        visit_generics.params.push(syn::parse_quote!(__V));
        let (visit_impl, _, _) = visit_generics.split_for_impl();
        let predicates = where_clause.map(|w| &w.predicates);
        quote! {
            #[automatically_derived]
            impl #visit_impl #form::VisitFields<__V> for #ty #ty_generics
            where
                #(#bounds,)*
                #predicates
            {
                const FIELD_COUNT: usize = #count;

                fn visit_index(#f: &mut __V, index: usize) {
                    match index {
                        #(#indices => { #bodies })*
                        _ => {}
                    }
                }
            }
        }
    }
}

// Enum form value: unit variants and variants with one form value; the active one is validated and shown.
fn expand_enum(
    input: &DeriveInput,
    data: &syn::DataEnum,
    attrs: &TypeAttrs,
    root: &syn::Path,
) -> syn::Result<TokenStream2> {
    let ty = &input.ident;
    if attrs.messages.is_some() || attrs.ids.is_some() || attrs.help_ids.is_some() || attrs.prefix.is_some() {
        return Err(Error::new(
            ty.span(),
            "enum forms take `crate`, `check` and `context`; labels come from the variants' own types",
        ));
    }
    let form = quote!(#root::form);
    let ty_generics = input.generics.split_for_impl().1;
    let (v, f, s) = (
        Ident::new("v", Span::mixed_site()),
        Ident::new("f", Span::mixed_site()),
        Ident::new("s", Span::mixed_site()),
    );
    let (mut keys, mut checks, mut bodies, mut bounds) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut edits = Vec::new();
    let edit_ty = format_ident!("{}Edit", ty);
    for variant in &data.variants {
        let rename = variant_rename(variant)?;
        let payload = match &variant.fields {
            Fields::Unit => continue,
            Fields::Unnamed(u) if u.unnamed.len() == 1 => &u.unnamed[0].ty,
            _ => {
                return Err(Error::new(
                    variant.ident.span(),
                    "enum form variants are units or hold one form value: `Card(Card)`",
                ));
            }
        };
        let var = &variant.ident;
        let name = var.to_string();
        let key = rename.unwrap_or_else(|| kebab(&name));
        let ident = format_ident!("{}", kebab(&name).replace('-', "_"), span = var.span());
        let i = keys.len();
        let pick = quote! {
            |#s| match #s {
                #ty::#var(#s) => ::core::option::Option::Some(#s),
                #[allow(unreachable_patterns)]
                _ => ::core::option::Option::None,
            }
        };
        keys.push(Key {
            doc: format!("Variant `{key}`."),
            ident: ident.clone(),
            ty: quote!(#form::VariantKey<#ty #ty_generics, #payload>),
            init: quote!(#form::VariantKey::<#ty #ty_generics, #payload>::new(#key, #i, #pick, #pick).with_edit(|#s| #edit_ty::#var(#s))),
        });
        checks.push(quote!(#v.variant(Self::KEYS.#ident);));
        let e = Ident::new("e", Span::mixed_site());
        edits.push(EditArm {
            doc: format!("Edit inside variant `{key}`."),
            variant: var.clone(),
            apply: quote!(#edit_ty::#var(#e) => match self {
                Self::#var(#s) => #form::FormModel::apply(#s, #e).map(#edit_ty::#var),
                #[allow(unreachable_patterns)]
                _ => ::core::option::Option::None,
            }),
            conform: {
                let (cxt, out) = conform_idents();
                quote!(if let Self::#var(#s) = self {
                    #out.extend(
                        #form::FormModel::conform(#s, Self::KEYS.#ident.context(#cxt))
                            .into_iter()
                            .map(#edit_ty::#var),
                    );
                })
            },
            path: {
                let (prefix, here) = (prefix_ident(), Ident::new("here", Span::mixed_site()));
                quote!(#edit_ty::#var(#e) => {
                    let #here = #form::FieldPath::under(#prefix, #key);
                    match self {
                        Self::#var(#s) => #form::FormModel::edit_path_under(#s, #e, ::core::option::Option::Some(&#here)),
                        #[allow(unreachable_patterns)]
                        _ => #here,
                    }
                })
            },
            payload: Some(quote!(<#payload as #form::FormModel>::Edit)),
        });
        bodies.push(quote!(#form::VisitVariant::visit_variant(#f, Self::KEYS.#ident);));
        bounds.push(quote!(__V: #form::VisitVariant<#ty #ty_generics, #payload>));
    }
    let shared = Shared {
        input,
        form: &form,
        v: &v,
        f: &f,
        attrs,
    };
    let keys_doc = format!("Form keys of [`{ty}`], one per payload variant; `{ty}::KEYS` holds them.");
    let indices: Vec<_> = (0..keys.len()).collect();
    let keys_items = shared.keys(&keys_doc, &keys, &[]);
    let model = shared.model(&quote!(#(#checks)*), &edits);
    let visit = shared.visit(&bounds, keys.len(), &indices, &bodies);
    Ok(quote!(#keys_items #model #visit))
}

pub(crate) fn expand_context(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let root = type_attrs(&input.attrs)?.root.unwrap_or_else(crate::model_host);
    let ty = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #root::form::Provide<Self> for #ty #ty_generics #where_clause {
            fn provide(&self) -> &Self {
                self
            }
        }
    })
}

pub(crate) fn expand_pick(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let root = type_attrs(&input.attrs)?.root.unwrap_or_else(crate::model_host);
    let ty = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #root::form::FieldInput for #ty #ty_generics #where_clause {
            type Kind = #root::form::kind::Pick;
        }
    })
}

fn variant_rename(variant: &syn::Variant) -> syn::Result<Option<String>> {
    let mut rename = None;
    for attr in variant.attrs.iter().filter(|a| a.path().is_ident("form")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("rename") {
                rename = Some(meta.value()?.parse::<LitStr>()?.value());
                Ok(())
            } else {
                Err(meta.error("expected `rename = \"..\"`"))
            }
        })?;
    }
    Ok(rename)
}
