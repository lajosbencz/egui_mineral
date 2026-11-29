use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Attribute, Error, Expr, ExprClosure, Ident, Token, Type, Visibility, braced, bracketed, parenthesized,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    spanned::Spanned,
};

use crate::key_salt::kebab;

// `kit = path; core = path;` then components, as a stylekit's `view!` forwards them.
pub(crate) struct Input {
    kit: syn::Path,
    core: syn::Path,
    components: Vec<Component>,
}

struct Component {
    attrs: Vec<Attribute>,
    vis: Visibility,
    name: Ident,
    bind: Ident,
    ty: Type,
    params: Vec<(Ident, Type)>,
    act: Option<Type>,
    body: Vec<Item>,
}

enum Item {
    Prop(Ident, Expr),
    Flag(Ident),
    Node(Node),
}

enum Node {
    Field {
        field: Ident,
        items: Vec<Item>,
    },
    Element {
        name: Ident,
        args: Vec<Expr>,
        items: Option<Vec<Item>>,
    },
    // `Name(bind)` or `Name(bind.field, args..)`.
    Call {
        name: Ident,
        field: Option<Ident>,
        args: Vec<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Vec<Item>,
        otherwise: Option<Vec<Item>>,
    },
    For {
        bind: Ident,
        field: Ident,
        opts: Vec<Item>,
        body: Vec<Item>,
    },
    // `match bind.field { Enum::Variant(x) => { .. }, Enum::Unit => { .. }, _ => {} }`.
    Match {
        field: Ident,
        arms: Vec<Arm>,
    },
    Custom(Box<ExprClosure>),
}

struct Arm {
    pat: syn::Pat,
    // `Enum::Variant(x)`: the variant's key field and `x`; the body binds `x` to the variant's value.
    payload: Option<(Ident, Ident)>,
    body: Vec<Item>,
}

fn path_arg(input: ParseStream<'_>, name: &str) -> syn::Result<syn::Path> {
    let key: Ident = input.parse()?;
    if key != name {
        return Err(Error::new(key.span(), format!("expected `{name} = path;`")));
    }
    input.parse::<Token![=]>()?;
    let path = input.parse()?;
    input.parse::<Token![;]>()?;
    Ok(path)
}

impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let kit = path_arg(input, "kit")?;
        let core = path_arg(input, "core")?;
        let mut components = Vec::new();
        while !input.is_empty() {
            components.push(component(input)?);
        }
        Ok(Self { kit, core, components })
    }
}

fn component(input: ParseStream<'_>) -> syn::Result<Component> {
    let attrs = input.call(Attribute::parse_outer)?;
    let vis = input.parse()?;
    let kw: Ident = input.parse()?;
    if kw != "component" {
        return Err(Error::new(kw.span(), "expected `component Name(f: Type) { .. }`"));
    }
    let name: Ident = input.parse()?;
    let args;
    parenthesized!(args in input);
    let bind: Ident = args.parse()?;
    args.parse::<Token![:]>()?;
    let ty: Type = args.parse()?;
    let mut params = Vec::new();
    while args.parse::<Option<Token![,]>>()?.is_some() && !args.is_empty() {
        let p: Ident = args.parse()?;
        args.parse::<Token![:]>()?;
        params.push((p, args.parse()?));
    }
    let act = if input.parse::<Option<Token![->]>>()?.is_some() {
        Some(input.parse()?)
    } else {
        None
    };
    let body = block(input, &bind)?;
    Ok(Component {
        attrs,
        vis,
        name,
        bind,
        ty,
        params,
        act,
        body,
    })
}

fn block(input: ParseStream<'_>, bind: &Ident) -> syn::Result<Vec<Item>> {
    let content;
    braced!(content in input);
    items(&content, bind)
}

// Items separated by commas, optional after a `}`.
fn items(input: ParseStream<'_>, bind: &Ident) -> syn::Result<Vec<Item>> {
    let mut out = Vec::new();
    while !input.is_empty() {
        let (item, braced) = item(input, bind)?;
        out.push(item);
        if input.is_empty() {
            break;
        }
        if input.parse::<Option<Token![,]>>()?.is_none() && !braced {
            return Err(input.error("expected `,`"));
        }
    }
    Ok(out)
}

fn upper(ident: &Ident) -> bool {
    ident.to_string().starts_with(|c: char| c.is_ascii_uppercase())
}

// The item and whether it ended with a `}`.
fn item(input: ParseStream<'_>, bind: &Ident) -> syn::Result<(Item, bool)> {
    if input.peek(Token![if]) {
        return Ok((Item::Node(if_node(input, bind)?), true));
    }
    if input.peek(Token![match]) {
        return Ok((Item::Node(match_node(input, bind)?), true));
    }
    if input.peek(Token![for]) {
        input.parse::<Token![for]>()?;
        let item_bind: Ident = input.parse()?;
        input.parse::<Token![in]>()?;
        let owner: Ident = input.parse()?;
        if owner != *bind {
            return Err(Error::new(owner.span(), format!("expected `{bind}.field`")));
        }
        input.parse::<Token![.]>()?;
        let field: Ident = input.parse()?;
        let opts = if input.peek(syn::token::Bracket) {
            let content;
            bracketed!(content in input);
            items(&content, bind)?
        } else {
            Vec::new()
        };
        if opts.iter().any(|o| matches!(o, Item::Node(_))) {
            return Err(Error::new(field.span(), "list options are props and flags"));
        }
        let body = block(input, &item_bind)?;
        let node = Node::For {
            bind: item_bind,
            field,
            opts,
            body,
        };
        return Ok((Item::Node(node), true));
    }
    let ident: Ident = input
        .fork()
        .parse()
        .map_err(|_| input.error("expected a field, element, prop or flag"))?;
    if ident == *bind && input.peek2(Token![.]) {
        input.parse::<Ident>()?;
        input.parse::<Token![.]>()?;
        let field: Ident = input.parse()?;
        let (items, braced) = if input.peek(syn::token::Brace) {
            (block(input, bind)?, true)
        } else {
            (Vec::new(), false)
        };
        return Ok((Item::Node(Node::Field { field, items }), braced));
    }
    if upper(&ident) {
        input.parse::<Ident>()?;
        if ident == "Custom" {
            let content;
            braced!(content in input);
            let closure: ExprClosure = content.parse()?;
            return Ok((Item::Node(Node::Custom(Box::new(closure))), true));
        }
        let args: Vec<Expr> = if input.peek(syn::token::Paren) {
            let content;
            parenthesized!(content in input);
            Punctuated::<Expr, Token![,]>::parse_terminated(&content)?
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        if !input.peek(syn::token::Brace)
            && let Some((field, rest)) = component_arg(&args, bind)
        {
            let node = Node::Call {
                name: ident,
                field,
                args: rest,
            };
            return Ok((Item::Node(node), false));
        }
        let (items, braced) = if input.peek(syn::token::Brace) {
            (Some(block(input, bind)?), true)
        } else {
            (None, false)
        };
        return Ok((
            Item::Node(Node::Element {
                name: ident,
                args,
                items,
            }),
            braced,
        ));
    }
    input.parse::<Ident>()?;
    if input.peek(Token![:]) && !input.peek(Token![::]) {
        input.parse::<Token![:]>()?;
        return Ok((Item::Prop(ident, input.parse()?), false));
    }
    Ok((Item::Flag(ident), false))
}

// `bind` or `bind.field` first: the component binding and the args after it.
fn component_arg(args: &[Expr], bind: &Ident) -> Option<(Option<Ident>, Vec<Expr>)> {
    let (first, rest) = args.split_first()?;
    let field = match first {
        Expr::Path(p) if p.path.is_ident(bind) => None,
        Expr::Field(f) => match (&*f.base, &f.member) {
            (Expr::Path(p), syn::Member::Named(m)) if p.path.is_ident(bind) => Some(m.clone()),
            _ => return None,
        },
        _ => return None,
    };
    Some((field, rest.to_vec()))
}

fn match_node(input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
    input.parse::<Token![match]>()?;
    let owner: Ident = input.parse()?;
    if owner != *bind {
        return Err(Error::new(owner.span(), format!("expected `{bind}.field`")));
    }
    input.parse::<Token![.]>()?;
    let field: Ident = input.parse()?;
    let content;
    braced!(content in input);
    let mut arms = Vec::new();
    while !content.is_empty() {
        let pat = syn::Pat::parse_multi(&content)?;
        if content.peek(Token![if]) {
            return Err(content.error("`match` arms in `view!` take no guards; use `if` inside the arm"));
        }
        content.parse::<Token![=>]>()?;
        let payload = payload(&pat);
        let body = block(&content, payload.as_ref().map_or(bind, |(_, x)| x))?;
        content.parse::<Option<Token![,]>>()?;
        arms.push(Arm { pat, payload, body });
    }
    Ok(Node::Match { field, arms })
}

// `Enum::Variant(x)`: the snake case key of `Variant` and `x`.
fn payload(pat: &syn::Pat) -> Option<(Ident, Ident)> {
    let syn::Pat::TupleStruct(t) = pat else { return None };
    let [syn::Pat::Ident(x)] = t.elems.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    if x.subpat.is_some() || x.by_ref.is_some() {
        return None;
    }
    let variant = &t.path.segments.last()?.ident;
    let key = format_ident!(
        "{}",
        kebab(&variant.to_string()).replace('-', "_"),
        span = variant.span()
    );
    Some((key, x.ident.clone()))
}

fn if_node(input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
    input.parse::<Token![if]>()?;
    let cond = Box::new(Expr::parse_without_eager_brace(input)?);
    let then = block(input, bind)?;
    let otherwise = if input.parse::<Option<Token![else]>>()?.is_some() {
        if input.peek(Token![if]) {
            Some(vec![Item::Node(if_node(input, bind)?)])
        } else {
            Some(block(input, bind)?)
        }
    } else {
        None
    };
    Ok(Node::If { cond, then, otherwise })
}

// Fields `items` place on `bind`; a field placed twice is an error, except once per `if` branch.
fn placed(items: &[Item]) -> syn::Result<Vec<Ident>> {
    let mut out: Vec<Ident> = Vec::new();
    for item in items {
        let fields = match item {
            Item::Node(Node::For { field, body, .. }) => {
                placed(body)?;
                vec![field.clone()]
            }
            Item::Node(Node::Field { field, .. } | Node::Call { field: Some(field), .. }) => vec![field.clone()],
            Item::Node(Node::Element { items: Some(items), .. }) => placed(items)?,
            Item::Node(Node::Match { field, arms }) => {
                let mut either = Vec::new();
                for arm in arms {
                    if arm.payload.is_some() {
                        placed(&arm.body)?;
                        either.push(field.clone());
                    } else {
                        either.extend(placed(&arm.body)?);
                    }
                }
                let mut out = Vec::new();
                for f in either {
                    if !out.contains(&f) {
                        out.push(f);
                    }
                }
                out
            }
            Item::Node(Node::If { then, otherwise, .. }) => {
                let mut either = placed(then)?;
                for f in otherwise.as_deref().map(placed).transpose()?.unwrap_or_default() {
                    if !either.contains(&f) {
                        either.push(f);
                    }
                }
                either
            }
            _ => Vec::new(),
        };
        for f in fields {
            if out.contains(&f) {
                return Err(Error::new(f.span(), format!("`{f}` is already placed")));
            }
            out.push(f);
        }
    }
    Ok(out)
}

// Layout options a container reads from its child.
const CELL: [&str; 3] = ["stretch", "width", "align"];

struct Gen<'a> {
    core: &'a syn::Path,
    // Hygienic names of the generated form ui and action slot.
    f: Ident,
    act: Ident,
    prefix: String,
    count: usize,
}

impl Gen<'_> {
    // Next default salt part of an element: `<component>-<n>`.
    fn salt(&mut self) -> String {
        self.count = self.count.saturating_add(1);
        format!("{}-{}", self.prefix, self.count)
    }

    // `expr` evaluated with `bind` as the shared value, before the node borrows the form.
    fn val(&self, bind: &Ident, expr: &Expr) -> TokenStream2 {
        let f = &self.f;
        quote_spanned! {expr.span()=>
            {
                #[allow(unused_variables)]
                let #bind = #f.value();
                #expr
            }
        }
    }

    // `f.cell(..)` from the layout options among `items`.
    fn cell(&self, bind: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f.clone());
        let mut calls = Vec::new();
        for item in items {
            match item {
                Item::Flag(i) if i == "stretch" => calls.push(quote!(.stretch(1.0))),
                Item::Prop(i, e) if i == "stretch" || i == "width" => {
                    let v = self.val(bind, e);
                    calls.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Prop(i, e) if i == "align" => {
                    let a = align(core, e)?;
                    calls.push(quote!(.align(#a)));
                }
                Item::Flag(i) if CELL.contains(&i.to_string().as_str()) => {
                    return Err(Error::new(i.span(), format!("`{i}` takes a value: `{i}: ..`")));
                }
                _ => {}
            }
        }
        if calls.is_empty() {
            return Ok(quote!());
        }
        Ok(quote!(#f.cell(#core::form::Cell::new() #(#calls)*);))
    }

    fn nodes(&mut self, bind: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let mut out = Vec::new();
        for item in items {
            match item {
                Item::Node(n) => out.push(self.node(bind, n)?),
                Item::Prop(i, _) | Item::Flag(i) => {
                    return Err(Error::new(i.span(), "props and flags come inside an element or field"));
                }
            }
        }
        Ok(quote!(#(#out)*))
    }

    fn node(&mut self, bind: &Ident, node: &Node) -> syn::Result<TokenStream2> {
        match node {
            Node::Field { field, items } => self.field(bind, field, items),
            Node::Element { name, args, items } => self.element(bind, name, args, items.as_deref()),
            Node::Call { name, field, args } => Ok(self.call(bind, name, field.as_ref(), args)),
            Node::If { cond, then, otherwise } => {
                let c = self.val(bind, cond);
                let then = self.nodes(bind, then)?;
                let otherwise = match otherwise {
                    Some(o) => {
                        let o = self.nodes(bind, o)?;
                        quote!(else { #o })
                    }
                    None => quote!(),
                };
                Ok(quote!(if #c { #then } #otherwise))
            }
            Node::For {
                bind: item,
                field,
                opts,
                body,
            } => self.list(bind, item, field, opts, body),
            Node::Custom(closure) => {
                let f = &self.f;
                Ok(quote_spanned!(closure.span()=> #f.content(#closure);))
            }
            Node::Match { field, arms } => self.match_node(bind, field, arms),
        }
    }

    // The arm is picked on the shared value, with payload bindings as `_`; a payload arm places the variant's
    // fields through the nested enum value.
    fn match_node(&mut self, bind: &Ident, field: &Ident, arms: &[Arm]) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f.clone());
        let mut tests = Vec::new();
        let mut bodies = Vec::new();
        for (i, arm) in arms.iter().enumerate() {
            let pat = match (&arm.pat, &arm.payload) {
                (syn::Pat::TupleStruct(t), Some(_)) => {
                    let path = &t.path;
                    quote!(#path(_))
                }
                (pat, _) => quote!(#pat),
            };
            tests.push(quote!(#pat => #i,));
            let body = match &arm.payload {
                Some((key, x)) => {
                    let inner = self.nodes(x, &arm.body)?;
                    quote! {
                        #f.nested(__key, |#f| {
                            let __variant = #core::form::keys_of(&*#f).#key;
                            #f.variant(__variant, |#f| { #inner });
                        });
                    }
                }
                None => self.nodes(bind, &arm.body)?,
            };
            bodies.push(quote!(#i => { #body }));
        }
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        Ok(quote! {
            {
                #[allow(unused_variables)]
                let __key = #key;
                let __arm: usize = {
                    let #bind = #f.value();
                    #[allow(unreachable_patterns)]
                    match &#bind.#field {
                        #(#tests)*
                    }
                };
                match __arm {
                    #(#bodies)*
                    _ => {}
                }
            }
        })
    }

    fn field(&self, bind: &Ident, field: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f.clone());
        let cell = self.cell(bind, items)?;
        let mut lets = Vec::new();
        let mut calls = Vec::new();
        for (n, item) in items.iter().enumerate() {
            let v = format_ident!("__prop{}", n, span = Span::mixed_site());
            match item {
                Item::Prop(i, e) if !CELL.contains(&i.to_string().as_str()) => {
                    let val = self.val(bind, e);
                    lets.push(quote!(let #v = #val;));
                    calls.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Flag(i) if !CELL.contains(&i.to_string().as_str()) => {
                    calls.push(quote_spanned!(i.span()=> .#i(true)));
                }
                Item::Node(_) => return Err(Error::new(field.span(), "fields have no children")),
                _ => {}
            }
        }
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        let show = if calls.is_empty() {
            quote!(#f.show(__key);)
        } else {
            quote!(#f.show_with(__key, |__p| __p #(#calls)*);)
        };
        Ok(quote! {
            {
                let __key = #key;
                #(#lets)*
                #cell
                #show
            }
        })
    }

    // Built-in elements, else `Name::new(salt, args..)` with props as builder calls: a container with children,
    // else a widget.
    fn element(
        &mut self,
        bind: &Ident,
        name: &Ident,
        args: &[Expr],
        items: Option<&[Item]>,
    ) -> syn::Result<TokenStream2> {
        let (core, f, act) = (self.core, &self.f.clone(), &self.act.clone());
        let items = items.unwrap_or_default();
        let cell = self.cell(bind, items)?;
        let mut key = None;
        let mut on = None;
        let mut calls = Vec::new();
        let mut lets = Vec::new();
        let mut children = Vec::new();
        for (n, item) in items.iter().enumerate() {
            let v = format_ident!("__prop{}", n, span = Span::mixed_site());
            match item {
                Item::Prop(i, e) if i == "key" => key = Some(self.val(bind, e)),
                Item::Prop(i, e) if i == "on" => on = Some(self.val(bind, e)),
                Item::Prop(i, _) | Item::Flag(i) if CELL.contains(&i.to_string().as_str()) => {}
                Item::Prop(i, e) => {
                    let val = self.val(bind, e);
                    lets.push(quote!(let #v = #val;));
                    calls.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Flag(i) => calls.push(quote_spanned!(i.span()=> .#i(true))),
                Item::Node(n) => children.push(n),
            }
        }
        let part = key.unwrap_or_else(|| {
            let s = self.salt();
            quote!(#s)
        });
        lets.push(quote!(let __part = #part;));
        let salt = quote!(#f.salt(__part));
        let args: Vec<_> = args.iter().map(|a| self.val(bind, a)).collect();
        let arg_lets = args
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let v = format_ident!("__arg{}", n, span = Span::mixed_site());
                (v.clone(), quote!(let #v = #a;))
            })
            .collect::<Vec<_>>();
        let (arg_vars, arg_lets): (Vec<_>, Vec<_>) = arg_lets.into_iter().unzip();
        let body = {
            let mut out = Vec::new();
            for c in &children {
                out.push(self.node(bind, c)?);
            }
            quote!(#(#out)*)
        };
        let leaf = children.is_empty() && items.iter().all(|i| !matches!(i, Item::Node(_)));
        let shown = match name.to_string().as_str() {
            "Row" => quote!(#f.within(#core::form::Row::new(#salt.id_salt()) #(#calls)*, |#f| { #body });),
            "Column" => quote!(#f.within(#core::form::Column::new() #(#calls)*, |#f| { #body });),
            "Spacer" => self.spacer(&cell),
            "Section" => quote!(#f.section(#salt, #(#arg_vars),*);),
            "Filtered" => self.filtered(name, &arg_vars, &body)?,
            "Enabled" => {
                let [enabled] = &arg_vars[..] else {
                    return Err(Error::new(name.span(), "`Enabled(cond)` takes one `bool`"));
                };
                quote!(#f.enabled(#enabled, |#f| { #body });)
            }
            "Divider" => quote!(#f.divider();),
            "Submit" => quote!(#f.submit();),
            "FormError" => quote!(#f.form_error();),
            _ if leaf => {
                let clicked = on.map(|on| quote!(if __r.clicked() { *#act = Some(#on); }));
                quote! {
                    let __salt = #salt;
                    let __r = #f.content(|__ui, _| {
                        __ui.mineral(#name::new(__salt #(, #arg_vars)*) #(#calls)*).into_response()
                    });
                    #clicked
                }
            }
            _ => {
                if on.is_some() {
                    return Err(Error::new(name.span(), "`on` goes on a widget, not a container"));
                }
                quote! {
                    let __salt = #salt;
                    #f.within(#name::new(__salt #(, #arg_vars)*) #(#calls)*, |#f| { #body });
                }
            }
        };
        Ok(quote! {
            {
                #(#arg_lets)*
                #(#lets)*
                #cell
                #shown
            }
        })
    }

    // Takes the remaining width unless a layout prop sets its cell.
    fn spacer(&self, cell: &TokenStream2) -> TokenStream2 {
        let (core, f) = (self.core, &self.f);
        let cell = if cell.is_empty() {
            quote!(#f.cell(#core::form::Cell::new().stretch(1.0));)
        } else {
            quote!()
        };
        quote! {
            #cell
            #f.content(|__ui, _| __ui.allocate_response(#core::egui::Vec2::ZERO, #core::egui::Sense::hover()));
        }
    }

    fn filtered(&self, name: &Ident, args: &[Ident], body: &TokenStream2) -> syn::Result<TokenStream2> {
        let f = &self.f;
        let [keep] = args else {
            return Err(Error::new(
                name.span(),
                "`Filtered(keep)` takes one `FnMut(&str) -> bool`",
            ));
        };
        Ok(quote! {
            let mut __keep = #keep;
            #f.filtered(&mut __keep, |#f| { #body });
        })
    }

    fn call(&self, bind: &Ident, name: &Ident, field: Option<&Ident>, args: &[Expr]) -> TokenStream2 {
        let (core, f, act) = (self.core, &self.f.clone(), &self.act.clone());
        let args: Vec<_> = args.iter().map(|a| self.val(bind, a)).collect();
        match field {
            None => quote_spanned!(name.span()=> #name::place(#f, &mut *#act #(, #args)*);),
            Some(field) => {
                let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
                let place = quote_spanned!(name.span()=> #name::place);
                quote! {
                    {
                        let __key = #key;
                        #f.nested(__key, |#f| #place(#f, &mut *#act #(, #args)*));
                    }
                }
            }
        }
    }

    fn list(
        &mut self,
        bind: &Ident,
        item: &Ident,
        field: &Ident,
        opts: &[Item],
        body: &[Item],
    ) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f.clone());
        let (mut divider, mut remove, mut reorder, mut label, mut make) = (false, false, false, None, None);
        for o in opts {
            match o {
                Item::Flag(i) if i == "divider" => divider = true,
                Item::Flag(i) if i == "remove" => remove = true,
                Item::Flag(i) if i == "reorder" => reorder = true,
                Item::Prop(i, e) if i == "add" => label = Some(self.val(bind, e)),
                Item::Prop(i, e) if i == "add_with" => make = Some((i.clone(), self.val(bind, e))),
                Item::Prop(i, _) | Item::Flag(i) => {
                    return Err(Error::new(
                        i.span(),
                        "expected `divider`, `remove`, `reorder`, `add: label` or `add_with: expr`",
                    ));
                }
                Item::Node(_) => {}
            }
        }
        let add = match (label, make) {
            (Some(label), make) => Some((label, make.map(|(_, m)| m))),
            (None, Some((i, _))) => return Err(Error::new(i.span(), "`add_with` needs `add: label`")),
            (None, None) => None,
        };
        let inner = self.nodes(item, body)?;
        let li = Ident::new("__item", Span::mixed_site());
        let lc = quote!(#core::form::ListControl);
        let divider = divider.then(|| quote!(if #li.index() > 0 { #f.divider(); }));
        let mut controls = Vec::new();
        if reorder {
            controls.push(quote! {
                if #li.index() > 0 && #f.list_control("move-up", #lc::MoveUp).clicked() {
                    #li.move_to(#li.index().saturating_sub(1));
                }
                if #li.index().saturating_add(1) < #li.count() && #f.list_control("move-down", #lc::MoveDown).clicked() {
                    #li.move_to(#li.index().saturating_add(1));
                }
            });
        }
        if remove {
            controls.push(quote! {
                if #f.list_control("remove", #lc::Remove).clicked() {
                    #li.remove();
                }
            });
        }
        let content = if controls.is_empty() {
            inner
        } else {
            quote! {
                let __row = #f.salt("item").id_salt();
                #f.within(#core::form::Row::new(__row), |#f| {
                    #f.cell(#core::form::Cell::new().stretch(1.0));
                    #f.within(#core::form::Column::new(), |#f| { #inner });
                    #(#controls)*
                });
            }
        };
        let add = add.map(|(label, make)| {
            let make = make.unwrap_or_else(|| quote!(::core::default::Default::default()));
            quote! {
                let __label = #label;
                let __add = #lc::Add(::core::convert::AsRef::<str>::as_ref(&__label));
                if #f.list_control(::core::concat!(::core::stringify!(#field), "-add"), __add).clicked() {
                    let __new = #make;
                    #f.insert(__key, usize::MAX, __new);
                }
            }
        });
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        Ok(quote! {
            {
                let __key = #key;
                #f.list(__key, |#f, #li| {
                    #divider
                    #content
                });
                #add
            }
        })
    }
}

fn align(core: &syn::Path, e: &Expr) -> syn::Result<TokenStream2> {
    let Expr::Path(p) = e else {
        return Ok(quote!(#e));
    };
    let Some(i) = p.path.get_ident() else {
        return Ok(quote!(#e));
    };
    let a = match i.to_string().as_str() {
        "top" | "left" | "start" => quote!(Min),
        "center" => quote!(Center),
        "bottom" | "right" | "end" => quote!(Max),
        _ => {
            return Err(Error::new(
                i.span(),
                "expected `top`, `center`, `bottom`, `start` or `end`",
            ));
        }
    };
    Ok(quote!(#core::egui::Align::#a))
}

pub(crate) fn expand(input: &Input) -> syn::Result<TokenStream2> {
    let (kit, core) = (&input.kit, &input.core);
    let mut out = Vec::new();
    for c in &input.components {
        let Component {
            attrs,
            vis,
            name,
            bind,
            ty,
            params,
            act,
            body,
        } = c;
        let mut g = Gen {
            core,
            f: Ident::new("__f", Span::mixed_site()),
            act: Ident::new("__act", Span::mixed_site()),
            prefix: kebab(&name.to_string()),
            count: 0,
        };
        placed(body)?;
        let body = g.nodes(bind, body)?;
        let (f, a) = (&g.f, &g.act);
        let (pnames, ptys): (Vec<_>, Vec<_>) = params.iter().map(|(n, t)| (n, t)).unzip();
        let form_ui = quote!(#core::form::FormUi<'_, '_, '_, #kit, #ty>);
        let doc = format!("Form layout `{name}` of [`{}`], from `view!`.", quote!(#ty));
        let (generics, act_ty, show_ret, show_body) = match act {
            Some(t) => (
                quote!(),
                quote!(#t),
                quote!(#core::form::FormResponse<::core::option::Option<#t>>),
                quote! {
                    form.show_with(ui, |#f| {
                        let mut #a = ::core::option::Option::None;
                        Self::place(#f, &mut #a #(, #pnames)*);
                        #a
                    })
                },
            ),
            None => (
                quote!(<__A>),
                quote!(__A),
                quote!(#core::form::FormResponse),
                quote! {
                    form.show_with(ui, |#f| {
                        Self::place::<::core::convert::Infallible>(#f, &mut ::core::option::Option::None #(, #pnames)*);
                    })
                },
            ),
        };
        out.push(quote! {
            #(#attrs)*
            #[doc = #doc]
            #[derive(Clone, Copy, Debug)]
            #vis struct #name;

            #[automatically_derived]
            impl #name {
                /// Shows `form` in this layout.
                #vis fn show(
                    ui: &mut #core::widget::MineralUi<'_, #kit>,
                    form: #core::form::Form<'_, #ty>,
                    #(#pnames: #ptys,)*
                ) -> #show_ret {
                    #show_body
                }

                /// Places this layout's content in `f`, e.g. from another layout; actions go to `act`.
                #[allow(unused_variables, unused_mut, clippy::needless_pass_by_ref_mut)]
                #vis fn place #generics(
                    #f: &mut #form_ui,
                    #a: &mut ::core::option::Option<#act_ty>,
                    #(#pnames: #ptys,)*
                ) {
                    #body
                }
            }
        });
    }
    Ok(quote!(#(#out)*))
}

#[cfg(test)]
mod tests {
    use super::{Input, expand};

    fn error(src: &str) -> String {
        let input: Input = syn::parse_str(&format!("kit = k::K; core = c; {src}")).expect("parses");
        expand(&input).err().map_or_default(|e| e.to_string())
    }

    #[test]
    fn a_field_placed_twice_is_an_error_except_across_branches() {
        assert_eq!(error("component A(f: T) { f.x, Row { f.x } }"), "`x` is already placed");
        assert_eq!(error("component A(f: T) { if f.y { f.x } else { f.x } }"), "");
        assert_eq!(
            error("component A(f: T) { if f.y { f.x } f.x }"),
            "`x` is already placed"
        );
        assert_eq!(
            error("component A(f: T) { for i in f.l { i.x, i.x } }"),
            "`x` is already placed"
        );
    }

    #[test]
    fn props_need_an_element_and_list_options_are_known() {
        assert_eq!(
            error("component A(f: T) { stretch }"),
            "props and flags come inside an element or field"
        );
        assert!(error("component A(f: T) { for i in f.l [sort] { i.x } }").starts_with("expected `divider`"));
        assert_eq!(
            error("component A(f: T) { for i in f.l [add_with: 1] { i.x } }"),
            "`add_with` needs `add: label`"
        );
    }
}
