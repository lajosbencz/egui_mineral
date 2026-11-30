use proc_macro2::{Span, TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Attribute, Block, Error, Expr, Ident, Pat, Token, Type, Visibility, braced, bracketed, parenthesized,
    parse::{Parse, ParseStream, discouraged::Speculative},
    punctuated::Punctuated,
    spanned::Spanned,
    token,
};

use crate::key_salt::kebab;

// `kit = path; core = path;` then layout fns, as a stylekit's `view!` forwards them.
pub(crate) struct Input {
    kit: syn::Path,
    core: syn::Path,
    fns: Vec<ViewFn>,
    // Parse errors of single items; the rest still expands so tooling sees it.
    errors: Vec<Error>,
}

struct ViewFn {
    attrs: Vec<Attribute>,
    vis: Visibility,
    name: Ident,
    bind: Ident,
    ty: Type,
    params: Vec<(Pat, Type)>,
    body: Vec<Item>,
}

enum Item {
    Prop(Ident, Expr),
    Flag(Ident),
    // `cell.option` or `cell.option: value`.
    Cell(Ident, Option<Expr>),
    Node(Node),
}

enum Node {
    Field {
        field: Ident,
        items: Vec<Item>,
    },
    // `..bind`.
    Rest,
    Element {
        name: Ident,
        args: Vec<Expr>,
        items: Option<Vec<Item>>,
    },
    // `path(bind, args..)`, `path(bind.field, args..)`.
    Call {
        path: syn::Path,
        field: Option<Ident>,
        args: Vec<Expr>,
    },
    If {
        // `let pat =` of an `if let`.
        pat: Option<Pat>,
        cond: Box<Expr>,
        then: Vec<Item>,
        otherwise: Option<Vec<Item>>,
    },
    For {
        pat: Pat,
        source: ForSource,
        body: Vec<Item>,
    },
    Match {
        scrutinee: Box<Expr>,
        // `bind.field`: arms of a nested enum form field.
        field: Option<Ident>,
        arms: Vec<Arm>,
    },
    Let(Box<syn::Local>),
    Rust(Block),
}

enum ForSource {
    // `bind.field [options]`.
    List { field: Ident, opts: Vec<Item> },
    Expr(Box<Expr>),
}

struct Arm {
    pat: Pat,
    guard: Option<Expr>,
    // `Enum::Variant(x)` alternatives on a nested enum field: each variant's snake case key, and `x`.
    payload: Option<(Vec<Ident>, Ident)>,
    body: Vec<Item>,
}

struct Parser<'e> {
    errors: &'e mut Vec<Error>,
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
        let mut errors = Vec::new();
        let mut fns = Vec::new();
        while !input.is_empty() {
            fns.push(Parser { errors: &mut errors }.view_fn(input)?);
        }
        Ok(Self { kit, core, fns, errors })
    }
}

fn upper(ident: &Ident) -> bool {
    ident.to_string().starts_with(|c: char| c.is_ascii_uppercase())
}

// Tokens up to the next `,` at this level.
fn skip_item(input: ParseStream<'_>) {
    while !input.is_empty() && !input.peek(Token![,]) {
        if input.parse::<TokenTree>().is_err() {
            return;
        }
    }
}

enum Scope {
    // `bind`.
    Value,
    // `bind.field`.
    Field(Ident),
}

fn scope_of(e: &Expr, bind: &Ident) -> Option<Scope> {
    match e {
        Expr::Path(p) if p.path.is_ident(bind) => Some(Scope::Value),
        Expr::Field(f) => match (&*f.base, &f.member) {
            (Expr::Path(p), syn::Member::Named(m)) if p.path.is_ident(bind) => Some(Scope::Field(m.clone())),
            _ => None,
        },
        _ => None,
    }
}

// `Enum::Variant(x)`, or each alternative of an or-pattern of those binding the same `x`.
fn payload(pat: &Pat) -> Option<(Vec<Ident>, Ident)> {
    let alternatives: Vec<&Pat> = match pat {
        Pat::Or(o) => o.cases.iter().collect(),
        p => vec![p],
    };
    let mut keys = Vec::new();
    let mut bound: Option<Ident> = None;
    for alt in alternatives {
        let Pat::TupleStruct(t) = alt else { return None };
        let [Pat::Ident(x)] = t.elems.iter().collect::<Vec<_>>()[..] else {
            return None;
        };
        if x.subpat.is_some() || x.by_ref.is_some() || bound.as_ref().is_some_and(|b| *b != x.ident) {
            return None;
        }
        bound = Some(x.ident.clone());
        let variant = &t.path.segments.last()?.ident;
        keys.push(format_ident!(
            "{}",
            kebab(&variant.to_string()).replace('-', "_"),
            span = variant.span()
        ));
    }
    Some((keys, bound?))
}

// `path(bind, args..)` or `path(bind.field, args..)`.
fn call(input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
    let path = input.call(syn::Path::parse_mod_style)?;
    let content;
    parenthesized!(content in input);
    let args: Vec<Expr> = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?
        .into_iter()
        .collect();
    let Some((first, rest)) = args.split_first() else {
        return Err(Error::new(
            path.span(),
            format!("expected `{}({bind}, ..)`", quote!(#path)),
        ));
    };
    let field = match scope_of(first, bind) {
        Some(Scope::Value) => None,
        Some(Scope::Field(f)) => Some(f),
        None => {
            let msg = format!("the first argument is `{bind}` or `{bind}.field`");
            return Err(Error::new(first.span(), msg));
        }
    };
    Ok(Node::Call {
        path,
        field,
        args: rest.to_vec(),
    })
}

impl Parser<'_> {
    fn view_fn(&mut self, input: ParseStream<'_>) -> syn::Result<ViewFn> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = input.parse()?;
        input
            .parse::<Token![fn]>()
            .map_err(|e| Error::new(e.span(), "expected `fn name(bind: Type, ..) { .. }`"))?;
        let name: Ident = input.parse()?;
        let args;
        parenthesized!(args in input);
        let bind: Ident = args.parse()?;
        args.parse::<Token![:]>()?;
        let ty: Type = args.parse()?;
        let mut params = Vec::new();
        while args.parse::<Option<Token![,]>>()?.is_some() && !args.is_empty() {
            let p = Pat::parse_single(&args)?;
            args.parse::<Token![:]>()?;
            params.push((p, args.parse()?));
        }
        let body = self.block(input, &bind)?;
        Ok(ViewFn {
            attrs,
            vis,
            name,
            bind,
            ty,
            params,
            body,
        })
    }

    fn block(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<Vec<Item>> {
        let content;
        braced!(content in input);
        Ok(self.items(&content, bind))
    }

    // Items separated by commas, optional after a `}` or `;`; a broken item is recorded and skipped.
    fn items(&mut self, input: ParseStream<'_>, bind: &Ident) -> Vec<Item> {
        let mut out = Vec::new();
        while !input.is_empty() {
            // On a fork: a failed item leaves unparsed tokens in its groups, which would fail the whole input.
            let ahead = input.fork();
            let ended = match self.item(&ahead, bind) {
                Ok((item, ended)) => {
                    input.advance_to(&ahead);
                    out.push(item);
                    ended
                }
                Err(e) => {
                    self.errors.push(e);
                    skip_item(input);
                    false
                }
            };
            if input.is_empty() {
                break;
            }
            if input.peek(Token![,]) {
                let _: Option<Token![,]> = input.parse().ok().flatten();
            } else if !ended {
                self.errors.push(input.error("expected `,`"));
                skip_item(input);
            }
        }
        out
    }

    // The item and whether it ended with a `}` or `;`.
    fn item(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<(Item, bool)> {
        if input.peek(Token![if]) {
            return Ok((Item::Node(self.if_node(input, bind)?), true));
        }
        if input.peek(Token![match]) {
            return Ok((Item::Node(self.match_node(input, bind)?), true));
        }
        if input.peek(Token![for]) {
            return Ok((Item::Node(self.for_node(input, bind)?), true));
        }
        if input.peek(Token![let]) {
            let syn::Stmt::Local(local) = input.parse()? else {
                return Err(input.error("expected `let pat = expr;`"));
            };
            return Ok((Item::Node(Node::Let(Box::new(local))), true));
        }
        if input.peek(token::Brace) {
            return Ok((Item::Node(Node::Rust(input.parse()?)), true));
        }
        if input.peek(Token![..]) {
            input.parse::<Token![..]>()?;
            let owner: Ident = input.parse()?;
            if owner != *bind {
                return Err(Error::new(owner.span(), format!("expected `..{bind}`")));
            }
            return Ok((Item::Node(Node::Rest), false));
        }
        let ident: Ident = input
            .fork()
            .parse()
            .map_err(|_| input.error("expected a field, element, call, prop or flag"))?;
        if ident == "cell" && input.peek2(Token![.]) {
            input.parse::<Ident>()?;
            input.parse::<Token![.]>()?;
            let option: Ident = input.parse()?;
            let value = if input.parse::<Option<Token![:]>>()?.is_some() {
                Some(input.parse()?)
            } else {
                None
            };
            return Ok((Item::Cell(option, value), false));
        }
        if ident == *bind && input.peek2(Token![.]) {
            input.parse::<Ident>()?;
            input.parse::<Token![.]>()?;
            let field: Ident = input.parse()?;
            let (items, braced) = if input.peek(token::Brace) {
                (self.block(input, bind)?, true)
            } else {
                (Vec::new(), false)
            };
            return Ok((Item::Node(Node::Field { field, items }), braced));
        }
        if upper(&ident) {
            return self.element(input, bind);
        }
        if input.peek2(token::Paren) || input.peek2(Token![::]) {
            return Ok((Item::Node(call(input, bind)?), false));
        }
        input.parse::<Ident>()?;
        if input.peek(Token![:]) && !input.peek(Token![::]) {
            input.parse::<Token![:]>()?;
            return Ok((Item::Prop(ident, input.parse()?), false));
        }
        Ok((Item::Flag(ident), false))
    }

    // `Name(args..) { items }`, each part optional.
    fn element(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<(Item, bool)> {
        let name: Ident = input.parse()?;
        let args = if input.peek(token::Paren) {
            let content;
            parenthesized!(content in input);
            Punctuated::<Expr, Token![,]>::parse_terminated(&content)?
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        let (items, braced) = if input.peek(token::Brace) {
            (Some(self.block(input, bind)?), true)
        } else {
            (None, false)
        };
        Ok((Item::Node(Node::Element { name, args, items }), braced))
    }

    fn if_node(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
        input.parse::<Token![if]>()?;
        let pat = if input.parse::<Option<Token![let]>>()?.is_some() {
            let pat = Pat::parse_multi_with_leading_vert(input)?;
            input.parse::<Token![=]>()?;
            Some(pat)
        } else {
            None
        };
        let cond = Box::new(Expr::parse_without_eager_brace(input)?);
        let then = self.block(input, bind)?;
        let otherwise = if input.parse::<Option<Token![else]>>()?.is_some() {
            if input.peek(Token![if]) {
                Some(vec![Item::Node(self.if_node(input, bind)?)])
            } else {
                Some(self.block(input, bind)?)
            }
        } else {
            None
        };
        Ok(Node::If {
            pat,
            cond,
            then,
            otherwise,
        })
    }

    fn for_node(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
        input.parse::<Token![for]>()?;
        let pat = Pat::parse_multi_with_leading_vert(input)?;
        input.parse::<Token![in]>()?;
        let list = {
            let ahead = input.fork();
            ahead.parse::<Ident>().is_ok_and(|i| i == *bind)
                && ahead.parse::<Token![.]>().is_ok()
                && ahead.parse::<Ident>().is_ok()
                && (ahead.peek(token::Bracket) || ahead.peek(token::Brace))
        };
        let source = if list {
            input.parse::<Ident>()?;
            input.parse::<Token![.]>()?;
            let field: Ident = input.parse()?;
            {
                let opts = if input.peek(token::Bracket) {
                    let content;
                    bracketed!(content in input);
                    self.items(&content, bind)
                } else {
                    Vec::new()
                };
                if let Some(Item::Node(_) | Item::Cell(..)) =
                    opts.iter().find(|o| !matches!(o, Item::Prop(..) | Item::Flag(_)))
                {
                    return Err(Error::new(field.span(), "list options are props and flags"));
                }
                ForSource::List { field, opts }
            }
        } else {
            ForSource::Expr(Box::new(Expr::parse_without_eager_brace(input)?))
        };
        // A list item binds the item's fields.
        let body = match (&source, &pat) {
            (ForSource::List { .. }, Pat::Ident(i)) => self.block(input, &i.ident)?,
            (ForSource::List { .. }, p) => return Err(Error::new(p.span(), "a list item binds one name")),
            (ForSource::Expr(_), _) => self.block(input, bind)?,
        };
        Ok(Node::For { pat, source, body })
    }

    fn match_node(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<Node> {
        input.parse::<Token![match]>()?;
        let scrutinee = Box::new(Expr::parse_without_eager_brace(input)?);
        let field = match scope_of(&scrutinee, bind) {
            Some(Scope::Field(f)) => Some(f),
            _ => None,
        };
        let content;
        braced!(content in input);
        let mut arms = Vec::new();
        while !content.is_empty() {
            let pat = Pat::parse_multi_with_leading_vert(&content)?;
            let guard = if content.parse::<Option<Token![if]>>()?.is_some() {
                Some(content.parse()?)
            } else {
                None
            };
            content.parse::<Token![=>]>()?;
            let payload = field.as_ref().and_then(|_| payload(&pat));
            let arm_bind = payload.as_ref().map_or(bind, |(_, x)| x);
            let body = if content.peek(token::Brace) {
                self.block(&content, arm_bind)?
            } else {
                let (item, _) = self.item(&content, arm_bind)?;
                vec![item]
            };
            content.parse::<Option<Token![,]>>()?;
            arms.push(Arm {
                pat,
                guard,
                payload,
                body,
            });
        }
        Ok(Node::Match { scrutinee, field, arms })
    }
}

struct Gen<'a> {
    core: &'a syn::Path,
    // Hygienic name of the generated form ui.
    f: Ident,
    prefix: String,
    count: usize,
    errors: Vec<Error>,
}

impl Gen<'_> {
    // Next default salt part of an element: `<fn-name>-<n>`.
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

    // `f.cell(..)` from the `cell.` options among `items`.
    fn cell(&self, bind: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f);
        let mut calls = Vec::new();
        for item in items {
            let Item::Cell(option, value) = item else { continue };
            match (option.to_string().as_str(), value) {
                ("stretch", None) => calls.push(quote_spanned!(option.span()=> .stretch(1.0))),
                ("align", Some(e)) => {
                    let a = align(core, e)?;
                    calls.push(quote_spanned!(option.span()=> .align(#a)));
                }
                (_, Some(e)) => {
                    let v = self.val(bind, e);
                    calls.push(quote_spanned!(option.span()=> .#option(#v)));
                }
                (_, None) => {
                    return Err(Error::new(option.span(), format!("`cell.{option}` takes a value")));
                }
            }
        }
        if calls.is_empty() {
            return Ok(quote!());
        }
        Ok(quote!(#f.cell(#core::form::Cell::new() #(#calls)*);))
    }

    // Nodes in order; a broken node is recorded and left out.
    fn nodes(&mut self, bind: &Ident, items: &[Item]) -> TokenStream2 {
        let mut out = Vec::new();
        for item in items {
            let r = match item {
                Item::Node(n) => self.node(bind, n),
                Item::Prop(i, _) | Item::Flag(i) | Item::Cell(i, _) => Err(Error::new(
                    i.span(),
                    "props, flags and `cell.` options come inside an element or field",
                )),
            };
            match r {
                Ok(t) => out.push(t),
                Err(e) => self.errors.push(e),
            }
        }
        quote!(#(#out)*)
    }

    fn node(&mut self, bind: &Ident, node: &Node) -> syn::Result<TokenStream2> {
        let f = self.f.clone();
        match node {
            Node::Field { field, items } => self.field(bind, field, items),
            Node::Rest => Ok(quote!(#f.rest();)),
            Node::Element { name, args, items } => self.element(bind, name, args, items.as_deref()),
            Node::Call { path, field, args } => Ok(self.call(bind, path, field.as_ref(), args)),
            Node::If {
                pat,
                cond,
                then,
                otherwise,
            } => {
                let c = self.val(bind, cond);
                let head = pat.as_ref().map_or_else(|| quote!(if #c), |p| quote!(if let #p = #c));
                let then = self.nodes(bind, then);
                let otherwise = otherwise.as_ref().map(|o| {
                    let o = self.nodes(bind, o);
                    quote!(else { #o })
                });
                Ok(quote!(#head { #then } #otherwise))
            }
            Node::For { pat, source, body } => match source {
                ForSource::List { field, opts } => {
                    let Pat::Ident(item) = pat else {
                        return Err(Error::new(pat.span(), "a list item binds one name"));
                    };
                    self.list(bind, &item.ident, field, opts, body)
                }
                ForSource::Expr(e) => {
                    let e = self.val(bind, e);
                    let body = self.nodes(bind, body);
                    Ok(quote!(for #pat in #e { #body }))
                }
            },
            Node::Match { scrutinee, field, arms } => {
                if let Some(field) = field {
                    return Ok(self.variants(bind, field, arms));
                }
                let s = self.val(bind, scrutinee);
                let arms: Vec<_> = arms
                    .iter()
                    .map(|a| {
                        let (pat, body) = (&a.pat, self.nodes(bind, &a.body));
                        let guard = a.guard.as_ref().map(|g| quote!(if #g));
                        quote!(#pat #guard => { #body })
                    })
                    .collect();
                Ok(quote!(match #s { #(#arms)* }))
            }
            Node::Let(local) => {
                let syn::Local { pat, init, .. } = &**local;
                let Some(init) = init else {
                    return Ok(quote!(#local));
                };
                if let Some((_, d)) = &init.diverge {
                    return Err(Error::new(d.span(), "`let .. else` is not supported in `view!`"));
                }
                let e = self.val(bind, &init.expr);
                Ok(quote_spanned!(local.span()=> let #pat = #e;))
            }
            Node::Rust(block) => {
                let user_f = Ident::new("f", block.brace_token.span.open());
                Ok(quote! {
                    {
                        #[allow(unused_variables)]
                        let #user_f = &mut *#f;
                        #block
                    }
                })
            }
        }
    }

    // Arms picked on the shared value, then placed: a payload arm places the fields of whichever of its variants
    // is active through the nested enum value.
    fn variants(&mut self, bind: &Ident, field: &Ident, arms: &[Arm]) -> TokenStream2 {
        let (core, f) = (self.core, &self.f.clone());
        let mut tests = Vec::new();
        let mut bodies = Vec::new();
        for (i, arm) in arms.iter().enumerate() {
            let (pat, guard) = (&arm.pat, arm.guard.as_ref().map(|g| quote!(if #g)));
            tests.push(quote!(#pat #guard => #i,));
            let body = match &arm.payload {
                Some((keys, x)) => {
                    let inner = self.nodes(x, &arm.body);
                    quote! {
                        #f.nested(__key, |#f| {
                            #(
                                let __variant = #core::form::keys_of(&*#f).#keys;
                                #f.variant(__variant, |#f| { #inner });
                            )*
                        });
                    }
                }
                None => self.nodes(bind, &arm.body),
            };
            bodies.push(quote!(#i => { #body }));
        }
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        quote! {
            {
                #[allow(unused_variables)]
                let __key = #key;
                let __arm: usize = {
                    let #bind = #f.value();
                    #[allow(unused_variables, unreachable_patterns)]
                    match &#bind.#field {
                        #(#tests)*
                    }
                };
                match __arm {
                    #(#bodies)*
                    _ => {}
                }
            }
        }
    }

    // Props: `name: v` -> `.name(v)` evaluated before the node, `flag` -> `.flag(true)`.
    fn props(&self, bind: &Ident, items: &[Item], skip: &[&str]) -> (Vec<TokenStream2>, Vec<TokenStream2>) {
        let mut lets = Vec::new();
        let mut calls = Vec::new();
        for (n, item) in items.iter().enumerate() {
            match item {
                Item::Prop(i, _) if skip.iter().any(|s| i == s) => {}
                Item::Prop(i, e) => {
                    let v = format_ident!("__prop{}", n, span = Span::mixed_site());
                    let val = self.val(bind, e);
                    lets.push(quote!(let #v = #val;));
                    calls.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Flag(i) => calls.push(quote_spanned!(i.span()=> .#i(true))),
                Item::Cell(..) | Item::Node(_) => {}
            }
        }
        (lets, calls)
    }

    fn field(&self, bind: &Ident, field: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f);
        if items.iter().any(|i| matches!(i, Item::Node(_))) {
            return Err(Error::new(field.span(), "fields have no children"));
        }
        let cell = self.cell(bind, items)?;
        let (lets, calls) = self.props(bind, items, &[]);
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
        let f = &self.f.clone();
        let items = items.unwrap_or_default();
        let cell = self.cell(bind, items)?;
        let key = items.iter().find_map(|i| match i {
            Item::Prop(k, e) if k == "key" => Some(e),
            _ => None,
        });
        let on = items.iter().find_map(|i| match i {
            Item::Prop(k, e) if k == "on" => Some(e),
            _ => None,
        });
        let (mut lets, calls) = self.props(bind, items, &["key", "on"]);
        let children: Vec<&Node> = items
            .iter()
            .filter_map(|i| match i {
                Item::Node(n) => Some(n),
                _ => None,
            })
            .collect();
        let part = if let Some(k) = key {
            self.val(bind, k)
        } else {
            let s = self.salt();
            quote!(#s)
        };
        lets.push(quote!(let __part = #part;));
        let salt = quote!(#f.salt(__part));
        let (arg_vars, arg_lets): (Vec<_>, Vec<_>) = args
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let v = format_ident!("__arg{}", n, span = Span::mixed_site());
                let a = self.val(bind, a);
                (v.clone(), quote!(let #v = #a;))
            })
            .unzip();
        let mut body = Vec::new();
        for c in &children {
            match self.node(bind, c) {
                Ok(t) => body.push(t),
                Err(e) => self.errors.push(e),
            }
        }
        let body = quote!(#(#body)*);
        let shown = match self.builtin(name, &salt, &calls, &arg_vars, &body)? {
            Some(t) => t,
            _ if children.is_empty() => {
                let clicked = on.map(|on| {
                    let on = self.val(bind, on);
                    quote!(if __r.clicked() { let __act = #on; #f.emit(__act); })
                });
                quote! {
                    let __salt = #salt;
                    let __r = #f.content(|__ui, _| {
                        __ui.mineral(#name::new(__salt #(, #arg_vars)*) #(#calls)*).into_response()
                    });
                    #clicked
                }
            }
            _ => {
                if let Some(on) = on {
                    return Err(Error::new(on.span(), "`on` goes on a widget, not a container"));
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

    // Elements of the core: `Row`, `Column`, `Spacer`, `Section`, `Filtered`, `Enabled`, `Divider`, `Submit`,
    // `FormError`.
    fn builtin(
        &self,
        name: &Ident,
        salt: &TokenStream2,
        calls: &[TokenStream2],
        args: &[Ident],
        body: &TokenStream2,
    ) -> syn::Result<Option<TokenStream2>> {
        let (core, f) = (self.core, &self.f);
        Ok(Some(match name.to_string().as_str() {
            "Row" => quote!(#f.within(#core::form::Row::new(#salt.id_salt()) #(#calls)*, |#f| { #body });),
            "Column" => quote!(#f.within(#core::form::Column::new() #(#calls)*, |#f| { #body });),
            "Spacer" => quote!(#f.spacer();),
            "Section" => quote!(#f.section(#salt, #(#args),*);),
            "Filtered" => {
                let [keep] = args else {
                    return Err(Error::new(
                        name.span(),
                        "`Filtered(keep)` takes one `FnMut(&str) -> bool`",
                    ));
                };
                quote! {
                    let mut __keep = #keep;
                    #f.filtered(&mut __keep, |#f| { #body });
                }
            }
            "Enabled" => {
                let [enabled] = args else {
                    return Err(Error::new(name.span(), "`Enabled(cond)` takes one `bool`"));
                };
                quote!(#f.enabled(#enabled, |#f| { #body });)
            }
            "Divider" => quote!(#f.divider();),
            "Submit" => quote!(#f.submit();),
            "FormError" => quote!(#f.form_error();),
            _ => return Ok(None),
        }))
    }

    fn call(&self, bind: &Ident, path: &syn::Path, field: Option<&Ident>, args: &[Expr]) -> TokenStream2 {
        let (core, f) = (self.core, &self.f);
        let (vars, lets): (Vec<_>, Vec<_>) = args
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let v = format_ident!("__arg{}", n, span = Span::mixed_site());
                let a = self.val(bind, a);
                (v.clone(), quote!(let #v = #a;))
            })
            .unzip();
        let call = quote_spanned!(path.span()=> #path(#f #(, #vars)*));
        match field {
            None => quote!({ #(#lets)* #call; }),
            Some(field) => {
                let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
                quote! {
                    {
                        #(#lets)*
                        let __key = #key;
                        #f.nested(__key, |#f| { #call; });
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
        let mut calls = Vec::new();
        let (mut append, mut make) = (None, None);
        for o in opts {
            match o {
                Item::Prop(i, e) if i == "append" => append = Some((i, self.val(bind, e))),
                Item::Prop(i, e) if i == "make" => make = Some((i, self.val(bind, e))),
                Item::Prop(i, e) => {
                    let v = self.val(bind, e);
                    calls.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Flag(i) => calls.push(quote_spanned!(i.span()=> .#i(true))),
                Item::Cell(..) | Item::Node(_) => {}
            }
        }
        match (append, make) {
            (Some((i, label)), Some((_, make))) => {
                calls.push(quote_spanned!(i.span()=> .append_with(#label, #make)));
            }
            (Some((i, label)), None) => calls.push(quote_spanned!(i.span()=> .append(#label))),
            (None, Some((i, _))) => return Err(Error::new(i.span(), "`make` needs `append: label`")),
            (None, None) => {}
        }
        let inner = self.nodes(item, body);
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        Ok(quote! {
            {
                let __key = #key;
                let __controls = #core::form::ListControls::new() #(#calls)*;
                #f.list_with(__key, __controls, |#f, _| { #inner });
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

pub(crate) fn expand(input: &Input) -> TokenStream2 {
    let (kit, core) = (&input.kit, &input.core);
    let mut out = Vec::new();
    let mut errors: Vec<TokenStream2> = input.errors.iter().map(Error::to_compile_error).collect();
    for c in &input.fns {
        let ViewFn {
            attrs,
            vis,
            name,
            bind,
            ty,
            params,
            body,
        } = c;
        let mut g = Gen {
            core,
            f: Ident::new("__f", Span::mixed_site()),
            prefix: name.to_string().replace('_', "-"),
            count: 0,
            errors: Vec::new(),
        };
        let body = g.nodes(bind, body);
        errors.extend(g.errors.iter().map(Error::to_compile_error));
        let f = &g.f;
        let (pnames, ptys): (Vec<_>, Vec<_>) = params.iter().map(|(n, t)| (n, t)).unzip();
        let doc = (!attrs.iter().any(|a| a.path().is_ident("doc"))).then(|| {
            let doc = format!("Form layout `{name}` of [`{}`], from `view!`.", quote!(#ty));
            quote!(#[doc = #doc])
        });
        out.push(quote! {
            #(#attrs)*
            #doc
            #[allow(unused_variables, clippy::needless_pass_by_ref_mut)]
            #vis fn #name(
                #f: &mut #core::form::FormUi<'_, '_, '_, #kit, #ty>,
                #(#pnames: #ptys,)*
            ) {
                #body
            }
        });
    }
    quote!(#(#errors)* #(#out)*)
}

#[cfg(test)]
mod tests {
    use super::{Input, expand};

    fn error(src: &str) -> String {
        let input: Input = syn::parse_str(&format!("kit = k::K; core = c; {src}")).expect("parses");
        let out = expand(&input).to_string();
        out.split("compile_error ! {")
            .nth(1)
            .and_then(|e| e.split('"').nth(1))
            .unwrap_or_default()
            .to_owned()
    }

    #[test]
    fn props_need_an_element_and_list_options_need_add() {
        assert_eq!(
            error("fn a(p: T) { stretch }"),
            "props, flags and `cell.` options come inside an element or field"
        );
        assert_eq!(
            error("fn a(p: T) { for i in p.l [make: 1] { i.x } }"),
            "`make` needs `append: label`"
        );
        assert_eq!(error("fn a(p: T) { p.x { cell.width } }"), "`cell.width` takes a value");
    }

    #[test]
    fn a_broken_item_leaves_the_others_expanded() {
        let input: Input = syn::parse_str("kit = k::K; core = c; fn a(p: T) { Row(,), p.x }").expect("parses");
        let out = expand(&input).to_string();
        assert!(out.contains("compile_error"));
        assert!(out.contains(". x") && out.contains("fn a"));
    }

    #[test]
    fn calls_take_the_scope_first() {
        assert_eq!(error("fn a(p: T) { b(1) }"), "the first argument is `p` or `p.field`");
        assert_eq!(error("fn a(p: T) { b(p), c(p.x, 2) }"), "");
    }
}
