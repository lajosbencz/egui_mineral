use proc_macro2::{Span, TokenStream as TokenStream2, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::{
    Attribute, Block, Error, Expr, Generics, Ident, Pat, Token, Type, Visibility, braced, bracketed, parenthesized,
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
    // `<..>` and `where ..`, forwarded to the fn and its `<Name>Props`.
    generics: Generics,
    // `bind p: T`; `None` for a layout over no value.
    bind: Option<(Ident, Type)>,
    // `context c: C`: `c` is `&C`, the value's `FormModel::Context`.
    context: Option<(Ident, Type)>,
    params: Vec<Param>,
    // `-> A`: the layout returns `Vec<A>`.
    action: Option<Type>,
    body: Vec<Item>,
}

struct Param {
    pat: Pat,
    ty: Type,
    // `= expr`: a named prop of `<Name>Props`.
    default: Option<Expr>,
}

enum Item {
    Prop(Ident, Expr),
    Flag(Ident),
    // `.method(args..)`: a builder call with any number of arguments.
    Method(Ident, Vec<Expr>),
    // `response_method => action` or `=> set ..`.
    Event(Ident, Reaction),
    // `cell.option` or `cell.option: value`.
    Cell(Ident, Option<Expr>),
    Node(Node),
}

enum Reaction {
    Action(Expr),
    // `set bind.field = expr`, in order.
    Set(Vec<(Ident, Expr)>),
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
    // `path(bind, args..) { props } => map`, `path(bind.field, args..)`, `path(args..)`.
    Call {
        path: syn::Path,
        scope: Scope,
        args: Vec<Expr>,
        props: Option<Vec<Item>>,
        map: Option<Expr>,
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
        // `(x, item)` of a list: the `ListItem` handle.
        handle: Option<Ident>,
        // `=> rows` of a list: a local bound to its row rects, or a place they are assigned to (`=> *rects`).
        rows: Option<Box<Expr>>,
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
    // `bind[key]`: a `NestedKey` expression.
    Key(Box<Expr>),
    // Neither: a layout over no value.
    Unbound,
}

fn scope_of(e: &Expr, bind: &Ident) -> Option<Scope> {
    match e {
        Expr::Path(p) if p.path.is_ident(bind) => Some(Scope::Value),
        Expr::Index(i) => match &*i.expr {
            Expr::Path(p) if p.path.is_ident(bind) => Some(Scope::Key(i.index.clone())),
            _ => None,
        },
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

// `x` or `(x, item)` of a list loop.
fn list_pattern(pat: &Pat) -> syn::Result<(Ident, Option<Ident>)> {
    let one = |p: &Pat| match p {
        Pat::Ident(i) if i.subpat.is_none() && i.by_ref.is_none() => Some(i.ident.clone()),
        _ => None,
    };
    if let Some(x) = one(pat) {
        return Ok((x, None));
    }
    if let Pat::Tuple(t) = pat
        && let [x, h] = t.elems.iter().collect::<Vec<_>>()[..]
        && let (Some(x), Some(h)) = (one(x), one(h))
    {
        return Ok((x, Some(h)));
    }
    Err(Error::new(pat.span(), "a list item binds `x` or `(x, item)`"))
}

// `path(bind, args..)`, `path(bind.field, args..)`, `path(bind[key], args..)` or `path(args..)`.
fn call(input: ParseStream<'_>, bind: &Ident) -> syn::Result<(syn::Path, Scope, Vec<Expr>)> {
    let path = input.call(syn::Path::parse_mod_style)?;
    let content;
    parenthesized!(content in input);
    let args: Vec<Expr> = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?
        .into_iter()
        .collect();
    let scoped = args
        .split_first()
        .and_then(|(first, rest)| Some((scope_of(first, bind)?, rest)));
    Ok(match scoped {
        Some((scope, rest)) => (path, scope, rest.to_vec()),
        None => (path, Scope::Unbound, args),
    })
}

// Braces whose first item is a prop, flag, `cell.` option or event.
fn starts_props(input: ParseStream<'_>) -> syn::Result<bool> {
    let content;
    braced!(content in input);
    if content.is_empty() {
        return Ok(true);
    }
    if content.peek(Token![.]) && !content.peek(Token![..]) {
        return Ok(true);
    }
    let i: Ident = content.parse()?;
    Ok((i == "cell" && content.peek(Token![.]))
        || (content.peek(Token![:]) && !content.peek(Token![::]))
        || content.peek(Token![=>])
        || content.peek(Token![,])
        || content.is_empty())
}

// After `event =>`: an action, `set bind.field = expr`, or `{ set ..; set ..; }`; whether a `,` is optional next.
fn reaction(input: ParseStream<'_>, bind: &Ident) -> syn::Result<(Reaction, bool)> {
    let is_set = |i: ParseStream<'_>| i.fork().parse::<Ident>().is_ok_and(|s| s == "set");
    if is_set(input) {
        return Ok((Reaction::Set(vec![set(input, bind)?]), false));
    }
    if input.peek(token::Brace) {
        let ahead = input.fork();
        let content;
        braced!(content in ahead);
        if is_set(&content) {
            let mut sets = Vec::new();
            while !content.is_empty() {
                sets.push(set(&content, bind)?);
                if content.parse::<Option<Token![;]>>()?.is_none() && !content.is_empty() {
                    return Err(content.error("expected `;` after a `set`"));
                }
            }
            input.advance_to(&ahead);
            return Ok((Reaction::Set(sets), true));
        }
    }
    Ok((Reaction::Action(input.parse()?), false))
}

// `set bind.field = expr`.
fn set(input: ParseStream<'_>, bind: &Ident) -> syn::Result<(Ident, Expr)> {
    input.parse::<Ident>()?;
    let owner: Ident = input.parse()?;
    if owner != *bind {
        let msg = format!("`set` takes a field of `{bind}`: `set {bind}.field = ..`");
        return Err(Error::new(owner.span(), msg));
    }
    input.parse::<Token![.]>()?;
    let field: Ident = input.parse()?;
    input.parse::<Token![=]>()?;
    Ok((field, input.parse()?))
}

impl Parser<'_> {
    fn view_fn(&mut self, input: ParseStream<'_>) -> syn::Result<ViewFn> {
        let attrs = input.call(Attribute::parse_outer)?;
        let vis = input.parse()?;
        input
            .parse::<Token![fn]>()
            .map_err(|e| Error::new(e.span(), "expected `fn name(bind p: Type, ..) { .. }`"))?;
        let name: Ident = input.parse()?;
        let mut generics: Generics = input.parse()?;
        let args;
        parenthesized!(args in input);
        // `bind p: T`; a param named `bind` is `bind: T`.
        let bind = if args.fork().parse::<Ident>().is_ok_and(|b| b == "bind") && args.peek2(syn::Ident) {
            args.parse::<Ident>()?;
            let name: Ident = args.parse()?;
            args.parse::<Token![:]>()?;
            let ty: Type = args.parse()?;
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
            Some((name, ty))
        } else {
            None
        };
        let mut params = Vec::new();
        let mut context = None;
        while !args.is_empty() {
            if args.fork().parse::<Ident>().is_ok_and(|c| c == "context") && args.peek2(syn::Ident) {
                let key: Ident = args.parse()?;
                let name: Ident = args.parse()?;
                args.parse::<Token![:]>()?;
                let ty: Type = args.parse()?;
                if context.replace((name, ty)).is_some() {
                    return Err(Error::new(key.span(), "one `context` param per layout"));
                }
                if !args.is_empty() {
                    args.parse::<Token![,]>()?;
                }
                continue;
            }
            let pat = Pat::parse_single(&args)?;
            args.parse::<Token![:]>()?;
            let ty = args.parse()?;
            let default = if args.parse::<Option<Token![=]>>()?.is_some() {
                Some(args.parse()?)
            } else {
                None
            };
            params.push(Param { pat, ty, default });
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
        }
        let action = if input.parse::<Option<Token![->]>>()?.is_some() {
            Some(input.parse()?)
        } else {
            None
        };
        generics.where_clause = input.parse()?;
        let value = bind.as_ref().map_or_else(unbound, |(b, _)| b.clone());
        let body = self.block(input, &value)?;
        Ok(ViewFn {
            attrs,
            vis,
            name,
            generics,
            bind,
            context,
            params,
            action,
            body,
        })
    }

    // `{ props }` after a field or call, told by its first item (`name: v`, `name =>`, `name,`, `cell.`); other
    // braces are the next item, a Rust block.
    fn prop_block(&mut self, input: ParseStream<'_>, bind: &Ident) -> Option<Vec<Item>> {
        if !input.peek(token::Brace) || !starts_props(&input.fork()).unwrap_or(false) {
            return None;
        }
        self.block(input, bind).ok()
    }

    fn block(&mut self, input: ParseStream<'_>, bind: &Ident) -> syn::Result<Vec<Item>> {
        let content;
        braced!(content in input);
        Ok(self.items(&content, bind))
    }

    // Items, a `,` after each optional except after an expression (a prop, event or mapped call); a broken item is
    // recorded and skipped.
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
                self.errors.push(input.error("expected `,` after an expression"));
                skip_item(input);
            }
        }
        out
    }

    // The item and whether the next one may follow without a `,`.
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
            return Ok((Item::Node(Node::Rest), true));
        }
        if input.peek(Token![.]) {
            input.parse::<Token![.]>()?;
            let method: Ident = input.parse()?;
            let content;
            parenthesized!(content in input);
            let args = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?;
            return Ok((Item::Method(method, args.into_iter().collect()), true));
        }
        let ident: Ident = input
            .fork()
            .parse()
            .map_err(|_| input.error("expected a field, element, call, prop, flag or `.method(..)`"))?;
        if ident == "cell" && input.peek2(Token![.]) {
            input.parse::<Ident>()?;
            input.parse::<Token![.]>()?;
            let option: Ident = input.parse()?;
            let value: Option<Expr> = if input.parse::<Option<Token![:]>>()?.is_some() {
                Some(input.parse()?)
            } else {
                None
            };
            let ended = value.is_none();
            return Ok((Item::Cell(option, value), ended));
        }
        if ident == *bind && input.peek2(Token![.]) {
            input.parse::<Ident>()?;
            input.parse::<Token![.]>()?;
            let field: Ident = input.parse()?;
            let items = self.prop_block(input, bind).unwrap_or_default();
            return Ok((Item::Node(Node::Field { field, items }), true));
        }
        if upper(&ident) {
            return self.element(input, bind);
        }
        if input.peek2(token::Paren) || input.peek2(Token![::]) {
            let (path, scope, args) = call(input, bind)?;
            let props = self.prop_block(input, bind);
            let map: Option<Expr> = if input.parse::<Option<Token![=>]>>()?.is_some() {
                Some(input.parse()?)
            } else {
                None
            };
            let ended = map.is_none();
            let node = Node::Call {
                path,
                scope,
                args,
                props,
                map,
            };
            return Ok((Item::Node(node), ended));
        }
        input.parse::<Ident>()?;
        if input.peek(Token![:]) && !input.peek(Token![::]) {
            input.parse::<Token![:]>()?;
            return Ok((Item::Prop(ident, input.parse()?), false));
        }
        if input.parse::<Option<Token![=>]>>()?.is_some() {
            let (reaction, ended) = reaction(input, bind)?;
            return Ok((Item::Event(ident, reaction), ended));
        }
        Ok((Item::Flag(ident), true))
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
        let items = if input.peek(token::Brace) {
            Some(self.block(input, bind)?)
        } else {
            None
        };
        Ok((Item::Node(Node::Element { name, args, items }), true))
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
                if opts
                    .iter()
                    .any(|o| !matches!(o, Item::Prop(..) | Item::Flag(_) | Item::Method(..)))
                {
                    return Err(Error::new(
                        field.span(),
                        "list options are props, flags and `.method(..)`s",
                    ));
                }
                ForSource::List { field, opts }
            }
        } else {
            ForSource::Expr(Box::new(Expr::parse_without_eager_brace(input)?))
        };
        let rows = match &source {
            ForSource::List { .. } if input.parse::<Option<Token![=>]>>()?.is_some() => {
                Some(Box::new(Expr::parse_without_eager_brace(input)?))
            }
            _ => None,
        };
        // A list item binds the item's fields, and optionally its `ListItem` handle.
        let (body, pat, handle) = match &source {
            ForSource::List { .. } => {
                let (item, handle) = list_pattern(&pat)?;
                (self.block(input, &item)?, pat, handle)
            }
            ForSource::Expr(_) => (self.block(input, bind)?, pat, None),
        };
        Ok(Node::For {
            pat,
            handle,
            rows,
            source,
            body,
        })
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
    // Hygienic names of the generated form ui and action list.
    f: Ident,
    acts: Ident,
    // The layout declares `-> A`.
    action: bool,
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
                Item::Prop(i, _) | Item::Flag(i) | Item::Method(i, _) | Item::Cell(i, _) | Item::Event(i, _) => {
                    Err(Error::new(
                        i.span(),
                        "props, flags, `.method(..)`s, events and `cell.` options come inside an element or field",
                    ))
                }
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
            Node::Call {
                path,
                scope,
                args,
                props,
                map,
            } => self.call(bind, path, scope, args, props.as_deref(), map.as_ref()),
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
            Node::For {
                pat,
                handle,
                rows,
                source,
                body,
            } => match source {
                ForSource::List { field, opts } => {
                    let (item, _) = list_pattern(pat)?;
                    let list = self.list(bind, &item, handle.as_ref(), field, opts, body)?;
                    Ok(match rows.as_deref() {
                        None => quote!(#list;),
                        Some(Expr::Path(p)) if p.qself.is_none() && p.path.get_ident().is_some() => {
                            quote!(let #p = #list;)
                        }
                        // A place outside the form value, written as is.
                        Some(place) => quote!(#place = #list;),
                    })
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
                let open = block.brace_token.span.open();
                let (user_f, user_acts, acts) = (Ident::new("f", open), Ident::new("actions", open), &self.acts);
                let stmts = &block.stmts;
                Ok(quote! {
                    {
                        #[allow(unused_variables)]
                        let #user_f = &mut *#f;
                        #[allow(unused_variables)]
                        let #user_acts = &mut #acts;
                        #(#stmts)*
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
                Item::Method(i, args) => {
                    let vars: Vec<_> = (0..args.len())
                        .map(|a| format_ident!("__prop{}_{}", n, a, span = Span::mixed_site()))
                        .collect();
                    for (v, e) in vars.iter().zip(args) {
                        let val = self.val(bind, e);
                        lets.push(quote!(let #v = #val;));
                    }
                    calls.push(quote_spanned!(i.span()=> .#i(#(#vars),*)));
                }
                Item::Cell(..) | Item::Node(_) | Item::Event(..) => {}
            }
        }
        (lets, calls)
    }

    // Actions of `event => action` items, pushed when `__r.event()` holds.
    fn events(&self, bind: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (acts, resp) = (&self.acts, response());
        let mut out = Vec::new();
        for item in items {
            let Item::Event(event, reaction) = item else { continue };
            let body = match reaction {
                Reaction::Action(action) => {
                    if !self.action {
                        return Err(Error::new(
                            event.span(),
                            "events need actions: declare `-> Action` on the layout fn",
                        ));
                    }
                    let v = self.val(bind, action);
                    quote!(#acts.push(#v);)
                }
                Reaction::Set(sets) => {
                    let (core, f) = (self.core, &self.f);
                    let sets = sets.iter().map(|(field, e)| {
                        let v = self.val(bind, e);
                        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
                        quote!({ let __v = #v; let __key = #key; #core::form::SetKey::set_on(__key, #f, __v); })
                    });
                    quote!(#(#sets)*)
                }
            };
            out.push(quote_spanned!(event.span()=> if #resp.#event() { #body }));
        }
        Ok(quote!(#(#out)*))
    }

    fn field(&self, bind: &Ident, field: &Ident, items: &[Item]) -> syn::Result<TokenStream2> {
        let (core, f, resp) = (self.core, &self.f, response());
        if items.iter().any(|i| matches!(i, Item::Node(_))) {
            return Err(Error::new(field.span(), "fields have no children"));
        }
        let cell = self.cell(bind, items)?;
        let (lets, calls) = self.props(bind, items, &[]);
        let events = self.events(bind, items)?;
        let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
        let show = if calls.is_empty() {
            quote!(#f.show(__key))
        } else {
            quote!(#f.show_with(__key, |__p| __p #(#calls)*))
        };
        Ok(quote! {
            {
                let __key = #key;
                #(#lets)*
                #cell
                #[allow(unused_variables)]
                let #resp = #show;
                #events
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
        let (f, resp) = (&self.f.clone(), response());
        let items = items.unwrap_or_default();
        if let Some(t) = self.list_element(bind, name, args, items)? {
            return Ok(t);
        }
        let cell = self.cell(bind, items)?;
        let key = items.iter().find_map(|i| match i {
            Item::Prop(k, e) if k == "key" => Some(e),
            _ => None,
        });
        let events = self.events(bind, items)?;
        let has_events = items.iter().any(|i| matches!(i, Item::Event(..)));
        let (mut lets, calls) = self.props(bind, items, &["key"]);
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
        let builtin = Builtin {
            name,
            salt: &salt,
            calls: &calls,
            args: &arg_vars,
            body: &body,
            parent: !children.is_empty(),
        };
        let shown = match self.builtin(&builtin)? {
            Some(_) if has_events => {
                return Err(Error::new(name.span(), "events go on fields, widgets and containers"));
            }
            Some(t) => t,
            _ if children.is_empty() => quote! {
                let __salt = #salt;
                #[allow(unused_variables)]
                let #resp = #f.content(|__ui, _| {
                    __ui.mineral(#name::new(__salt #(, #arg_vars)*) #(#calls)*).into_response()
                });
                #events
            },
            _ => quote! {
                let __salt = #salt;
                #[allow(unused_variables)]
                let #resp = #f.within(#name::new(__salt #(, #arg_vars)*) #(#calls)*, |#f| { #body });
                #events
            },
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

    // `ListAdd(p.list, label) { make: expr }`, `Controls(item)`: list parts placed by the layout.
    fn list_element(
        &self,
        bind: &Ident,
        name: &Ident,
        args: &[Expr],
        items: &[Item],
    ) -> syn::Result<Option<TokenStream2>> {
        let (core, f) = (self.core, &self.f);
        match name.to_string().as_str() {
            "ListAdd" => {
                let [list, label] = args else {
                    return Err(Error::new(
                        name.span(),
                        "`ListAdd(p.list, label)` takes a list and a label",
                    ));
                };
                let Some(Scope::Field(field)) = scope_of(list, bind) else {
                    return Err(Error::new(list.span(), format!("expected a list field `{bind}.list`")));
                };
                let mut make = quote!(::core::default::Default::default);
                for item in items {
                    match item {
                        Item::Prop(i, e) if i == "make" => make = self.val(bind, e),
                        Item::Prop(i, _)
                        | Item::Flag(i)
                        | Item::Method(i, _)
                        | Item::Cell(i, _)
                        | Item::Event(i, _) => {
                            return Err(Error::new(i.span(), "`ListAdd` takes the prop `make`"));
                        }
                        Item::Node(_) => return Err(Error::new(name.span(), "`ListAdd` has no children")),
                    }
                }
                let label = self.val(bind, label);
                let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
                Ok(Some(quote! {
                    {
                        let __label = #label;
                        let __make = #make;
                        let __key = #key;
                        #f.list_add(__key, __label, __make);
                    }
                }))
            }
            "Controls" => {
                let [Expr::Path(p)] = args else {
                    return Err(Error::new(name.span(), "`Controls(item)` takes a list item handle"));
                };
                let Some(handle) = p.path.get_ident() else {
                    return Err(Error::new(p.span(), "expected the `item` of `for (x, item) in ..`"));
                };
                if !items.is_empty() {
                    return Err(Error::new(name.span(), "`Controls` takes no props"));
                }
                let controls = item_controls(handle);
                Ok(Some(quote!(#handle.controls(#f, &#controls);)))
            }
            _ => Ok(None),
        }
    }

    // Elements of the core: `Row`, `Column`, `Table`, `Spacer`, `Section`, `Text`, `Note`, `Filtered`, `Enabled`,
    // `Divider`, `Submit`, `FormError`.
    fn builtin(&self, b: &Builtin<'_>) -> syn::Result<Option<TokenStream2>> {
        let (core, f) = (self.core, &self.f);
        let Builtin {
            name,
            salt,
            calls,
            args,
            body,
            parent,
        } = *b;
        let one = |what: &str| -> syn::Result<&Ident> {
            match args {
                [a] => Ok(a),
                _ => Err(Error::new(name.span(), format!("`{name}({what})` takes one argument"))),
            }
        };
        Ok(Some(match name.to_string().as_str() {
            "Row" | "Column" => {
                let container = if name == "Row" {
                    quote!(#core::form::Row::new(#salt.id_salt()))
                } else {
                    quote!(#core::form::Column::new())
                };
                let within = quote!(#f.within(#container #(#calls)*, |#f| { #body }););
                match args {
                    [] => within,
                    [label] => quote!(#f.labelled(#label, |#f| { #within });),
                    _ => {
                        return Err(Error::new(
                            name.span(),
                            format!("`{name}(label)` takes at most a label"),
                        ));
                    }
                }
            }
            "Buttons" => {
                quote!(#f.within(#core::form::Row::new(#salt.id_salt()) #(#calls)*, |#f| { #f.spacer(); #body });)
            }
            "Table" => {
                if !args.is_empty() {
                    return Err(Error::new(
                        name.span(),
                        "`Table` takes no arguments: headings come from the first row's fields or `headings: [..]`",
                    ));
                }
                quote!(#f.within(#core::form::Table::new(#salt.id_salt()) #(#calls)*, |#f| { #body });)
            }
            "Spacer" => quote!(#f.spacer();),
            "Section" => {
                let title = one("title")?;
                // `section` keys under the form and the nesting prefix itself.
                if parent {
                    quote!(#f.section_with(__part, #title, |#f| { #body });)
                } else {
                    quote!(#f.section(__part, #title);)
                }
            }
            "Text" => {
                let text = one("text")?;
                quote!(#f.text(#text, #core::form::TextRole::Body);)
            }
            "Note" => {
                let text = one("text")?;
                quote!(#f.text(#text, #core::form::TextRole::Note);)
            }
            "Filtered" => {
                let keep = one("keep")?;
                quote! {
                    let mut __keep = #keep;
                    #f.filtered(&mut __keep, |#f| { #body });
                }
            }
            "Enabled" => {
                let enabled = one("enabled")?;
                quote!(#f.enabled(#enabled, |#f| { #body });)
            }
            "Divider" => quote!(#f.divider();),
            "InlineLabel" => quote!(#f.inline_label();),
            "HiddenLabel" => quote!(#f.hidden_label();),
            "Submit" => quote!(#f.submit();),
            "FormError" => quote!(#f.form_error();),
            _ => return Ok(None),
        }))
    }

    // `path(f, args..)`; with props `path_with(f, args.., PathProps { props, ..Default::default() })`. The result
    // goes to this layout's actions, through `map` when given.
    fn call(
        &self,
        bind: &Ident,
        path: &syn::Path,
        scope: &Scope,
        args: &[Expr],
        props: Option<&[Item]>,
        map: Option<&Expr>,
    ) -> syn::Result<TokenStream2> {
        let (core, f, acts) = (self.core, &self.f, &self.acts);
        let (mut vars, mut lets): (Vec<_>, Vec<_>) = args
            .iter()
            .enumerate()
            .map(|(n, a)| {
                let v = format_ident!("__arg{}", n, span = Span::mixed_site());
                let a = self.val(bind, a);
                (v.clone(), quote!(let #v = #a;))
            })
            .unzip();
        let mut target = path.clone();
        if let Some(props) = props {
            let Some(last) = target.segments.last_mut() else {
                return Err(Error::new(path.span(), "expected a fn path"));
            };
            let props_ty = format_ident!(
                "{}Props",
                crate::messages::pascal(&last.ident.to_string()),
                span = last.ident.span()
            );
            last.ident = format_ident!("{}_with", last.ident, span = last.ident.span());
            let mut ty_path = path.clone();
            if let Some(l) = ty_path.segments.last_mut() {
                l.ident = props_ty;
            }
            let mut fields = Vec::new();
            for item in props {
                match item {
                    Item::Prop(i, e) => {
                        let v = self.val(bind, e);
                        fields.push(quote_spanned!(i.span()=> #i: #v));
                    }
                    Item::Flag(i) => fields.push(quote_spanned!(i.span()=> #i: true)),
                    Item::Cell(i, _) | Item::Event(i, _) | Item::Method(i, _) => {
                        return Err(Error::new(i.span(), "a call takes props and flags"));
                    }
                    Item::Node(_) => return Err(Error::new(path.span(), "a call has no children")),
                }
            }
            let v = Ident::new("__props", Span::mixed_site());
            lets.push(quote!(let #v = #ty_path { #(#fields,)* ..::core::default::Default::default() };));
            vars.push(v);
        }
        let call = quote_spanned!(path.span()=> #target(#f #(, #vars)*));
        let forward = if let Some(m) = map {
            quote_spanned!(m.span()=> #acts.extend(::core::iter::IntoIterator::into_iter(#call).map(#m));)
        } else {
            quote_spanned!(path.span()=> #core::form::IntoActions::into_actions(#call, &mut #acts);)
        };
        Ok(match scope {
            Scope::Value => quote!({ #(#lets)* #forward }),
            Scope::Unbound => quote!({ #(#lets)* #f.unbound(|#f| { #forward }); }),
            Scope::Field(field) => {
                let key = quote_spanned!(field.span()=> #core::form::keys_of(&*#f).#field);
                quote! {
                    {
                        #(#lets)*
                        let __key = #key;
                        #f.nested(__key, |#f| { #forward });
                    }
                }
            }
            Scope::Key(key) => {
                let key = self.val(bind, key);
                quote! {
                    {
                        #(#lets)*
                        let __key = #key;
                        #f.nested(__key, |#f| { #forward });
                    }
                }
            }
        })
    }

    fn list(
        &mut self,
        bind: &Ident,
        item: &Ident,
        handle: Option<&Ident>,
        field: &Ident,
        opts: &[Item],
        body: &[Item],
    ) -> syn::Result<TokenStream2> {
        let (core, f) = (self.core, &self.f.clone());
        // With `Controls(item)` in the body the item options go to the controls it places, not to the list's.
        let placed = handle.filter(|h| places_controls(body, h));
        let item_option = |i: &Ident| placed.is_some() && ["remove", "reorder", "drag"].iter().any(|o| i == o);
        let (mut calls, mut item_calls) = (Vec::new(), Vec::new());
        let (mut append, mut make) = (None, None);
        for o in opts {
            match o {
                Item::Prop(i, e) if i == "append" => append = Some((i, self.val(bind, e))),
                Item::Prop(i, e) if i == "make" => make = Some((i, self.val(bind, e))),
                Item::Prop(i, e) => {
                    let v = self.val(bind, e);
                    let to = if item_option(i) { &mut item_calls } else { &mut calls };
                    to.push(quote_spanned!(i.span()=> .#i(#v)));
                }
                Item::Flag(i) => {
                    let to = if item_option(i) { &mut item_calls } else { &mut calls };
                    to.push(quote_spanned!(i.span()=> .#i(true)));
                }
                Item::Method(i, args) => {
                    let args: Vec<_> = args.iter().map(|e| self.val(bind, e)).collect();
                    calls.push(quote_spanned!(i.span()=> .#i(#(#args),*)));
                    if placed.is_some() {
                        item_calls.push(quote_spanned!(i.span()=> .#i(#(#args),*)));
                    }
                }
                Item::Cell(..) | Item::Node(_) | Item::Event(..) => {}
            }
        }
        let controls_let = placed.map(|h| {
            let c = item_controls(h);
            quote!(let #c: #core::form::ListControls<'_, (), _> = #core::form::ListControls::new() #(#item_calls)*;)
        });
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
        let handle = handle.map_or_else(|| quote!(_), |h| quote!(#h));
        Ok(quote! {
            {
                #controls_let
                let __key = #key;
                let __controls = #core::form::ListControls::new() #(#calls)*;
                #f.list_with(__key, __controls, |#f, #handle| { #inner })
            }
        })
    }
}

// Hygienic name of the item controls `Controls(handle)` places.
fn item_controls(handle: &Ident) -> Ident {
    format_ident!("__controls_{}", handle, span = Span::mixed_site())
}

// `Controls(handle)` among `items`, at any depth.
fn places_controls(items: &[Item], handle: &Ident) -> bool {
    items.iter().any(|i| match i {
        Item::Node(n) => node_places_controls(n, handle),
        _ => false,
    })
}

fn node_places_controls(node: &Node, handle: &Ident) -> bool {
    match node {
        Node::Element { name, args, items } => {
            (name == "Controls" && matches!(&args[..], [Expr::Path(p)] if p.path.is_ident(handle)))
                || items.as_deref().is_some_and(|i| places_controls(i, handle))
        }
        Node::If { then, otherwise, .. } => {
            places_controls(then, handle) || otherwise.as_deref().is_some_and(|o| places_controls(o, handle))
        }
        Node::For { body, .. } => places_controls(body, handle),
        Node::Match { arms, .. } => arms.iter().any(|a| places_controls(&a.body, handle)),
        Node::Field { .. } | Node::Rest | Node::Call { .. } | Node::Let(_) | Node::Rust(_) => false,
    }
}

// Hygienic stand-in for the value of a layout without `bind`.
fn unbound() -> Ident {
    Ident::new("__value", Span::mixed_site())
}

// Hygienic name of a placed child's response, read by its events.
fn response() -> Ident {
    Ident::new("__r", Span::mixed_site())
}

// A built-in element's parts.
#[derive(Clone, Copy)]
struct Builtin<'a> {
    name: &'a Ident,
    salt: &'a TokenStream2,
    calls: &'a [TokenStream2],
    args: &'a [Ident],
    body: &'a TokenStream2,
    // Written with `{ .. }`.
    parent: bool,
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
    let mut out = Vec::new();
    let mut errors: Vec<TokenStream2> = input.errors.iter().map(Error::to_compile_error).collect();
    for c in &input.fns {
        match layout_fn(input, c, &mut errors) {
            Ok(t) => out.push(t),
            Err(e) => errors.push(e.to_compile_error()),
        }
    }
    quote!(#(#errors)* #(#out)*)
}

// The layout fn; with `= default` params also `<name>_with` taking them as `<Name>Props`.
fn layout_fn(input: &Input, c: &ViewFn, errors: &mut Vec<TokenStream2>) -> syn::Result<TokenStream2> {
    let (kit, core) = (&input.kit, &input.core);
    let ViewFn {
        attrs,
        name,
        bind,
        context,
        action,
        body,
        ..
    } = c;
    let mut g = Gen {
        core,
        f: Ident::new("__f", Span::mixed_site()),
        acts: Ident::new("__actions", Span::mixed_site()),
        action: action.is_some(),
        prefix: name.to_string().replace('_', "-"),
        count: 0,
        errors: Vec::new(),
    };
    let value = bind.as_ref().map_or_else(unbound, |(b, _)| b.clone());
    let body = g.nodes(&value, body);
    errors.extend(g.errors.iter().map(Error::to_compile_error));
    let (f, acts) = (&g.f, &g.acts);
    let (ret, act_ty, tail) = match action {
        Some(a) => (quote!(-> ::std::vec::Vec<#a>), quote!(#a), quote!(#acts)),
        None => (quote!(), quote!(::core::convert::Infallible), quote!()),
    };
    let ty = bind.as_ref().map_or_else(|| quote!(()), |(_, t)| quote!(#t));
    let doc = (!attrs.iter().any(|a| a.path().is_ident("doc"))).then(|| {
        let doc = match bind {
            // A generic param is no doc link.
            Some((_, t)) if c.generics.params.is_empty() => {
                format!("Form layout `{name}` of [`{}`], from `view!`.", quote!(#t))
            }
            Some((_, t)) => format!("Form layout `{name}` of `{}`, from `view!`.", quote!(#t)),
            None => format!("Layout `{name}`, from `view!`."),
        };
        quote!(#[doc = #doc])
    });
    let context = context
        .as_ref()
        .map(|(c, t)| quote_spanned!(c.span()=> let #c: &#t = #core::form::FormUi::context(&*#f);));
    let layout = |head: TokenStream2, unpack: TokenStream2| {
        quote! {
            #[allow(
                unused_variables,
                unused_mut,
                clippy::needless_pass_by_ref_mut,
                clippy::needless_update,
                clippy::unit_arg
            )]
            #head {
                #unpack
                #context
                let mut #acts: ::std::vec::Vec<#act_ty> = ::std::vec::Vec::new();
                #body
                #tail
            }
        }
    };
    let sig = Sig {
        fu: quote!(#f: &mut #core::form::FormUi<'_, '_, #kit, #ty>),
        ret,
        doc,
    };
    with_props(c, &sig, layout)
}

// Head parts shared by a layout fn and its `_with` form.
struct Sig {
    fu: TokenStream2,
    ret: TokenStream2,
    doc: Option<TokenStream2>,
}

// The layout fn from `layout(head, unpack)`; params with a default go to `<Name>Props` for `<name>_with`.
fn with_props(
    c: &ViewFn,
    sig: &Sig,
    layout: impl Fn(TokenStream2, TokenStream2) -> TokenStream2,
) -> syn::Result<TokenStream2> {
    let ViewFn {
        attrs,
        vis,
        name,
        generics,
        params,
        ..
    } = c;
    let Sig { fu, ret, doc } = sig;
    let wh = &generics.where_clause;
    let (required, named): (Vec<&Param>, Vec<&Param>) = params.iter().partition(|p| p.default.is_none());
    let (rpats, rtys): (Vec<_>, Vec<_>) = required.iter().map(|p| (&p.pat, &p.ty)).unzip();
    if named.is_empty() {
        let f = layout(
            quote!(#vis fn #name #generics(#fu, #(#rpats: #rtys,)*) #ret #wh),
            quote!(),
        );
        return Ok(quote!(#(#attrs)* #doc #f));
    }
    let (impl_g, ty_g, _) = generics.split_for_impl();
    let (turbofish, marker) = generic_parts(generics);
    let props = format_ident!(
        "{}Props",
        crate::messages::pascal(&name.to_string()),
        span = name.span()
    );
    let with = format_ident!("{}_with", name, span = name.span());
    let mut fields = Vec::new();
    let mut defaults = Vec::new();
    let mut idents = Vec::new();
    for p in &named {
        let Pat::Ident(i) = &p.pat else {
            return Err(Error::new(p.pat.span(), "a prop with a default binds one name"));
        };
        if borrows(&p.ty) {
            return Err(Error::new(p.ty.span(), "a prop with a default takes an owned type"));
        }
        let (i, t) = (&i.ident, &p.ty);
        let d = p.default.as_ref();
        fields.push(quote!(#[allow(missing_docs)] #vis #i: #t));
        defaults.push(quote!(#i: #d));
        idents.push(i);
    }
    let args: Vec<Ident> = (0..rtys.len())
        .map(|n| format_ident!("__arg{}", n, span = Span::mixed_site()))
        .collect();
    let f = Ident::new("__f", Span::mixed_site());
    let props_doc = format!("Props of [`{name}_with`]: its params with a default.");
    let short = format!("[`{name}_with`] with default props.");
    let main = layout(
        quote!(#vis fn #with #generics(#fu, #(#rpats: #rtys,)* __props: #props #ty_g) #ret #wh),
        quote!(let #props { #(#idents,)* .. } = __props;),
    );
    let (marker_field, marker_default) = marker
        .map(|m| {
            (
                quote!(#[doc(hidden)] #vis __marker: #m,),
                quote!(__marker: ::core::marker::PhantomData,),
            )
        })
        .unzip();
    Ok(quote! {
        #[doc = #props_doc]
        #vis struct #props #impl_g #wh { #(#fields,)* #marker_field }

        impl #impl_g ::core::default::Default for #props #ty_g #wh {
            fn default() -> Self {
                Self { #(#defaults,)* #marker_default }
            }
        }

        #(#attrs)* #doc #main

        #[doc = #short]
        #[allow(clippy::needless_pass_by_ref_mut)]
        #vis fn #name #generics(#fu, #(#args: #rtys,)*) #ret #wh {
            #with #turbofish(#f, #(#args,)* ::core::default::Default::default())
        }
    })
}

// `::<..>` of the type and const params, the lifetimes left to inference; and a `PhantomData` of every param, so
// `<Name>Props` uses each one whatever its fields.
fn generic_parts(generics: &Generics) -> (Option<TokenStream2>, Option<TokenStream2>) {
    let turbofish: Vec<&Ident> = generics
        .params
        .iter()
        .filter_map(|p| match p {
            syn::GenericParam::Type(t) => Some(&t.ident),
            syn::GenericParam::Const(c) => Some(&c.ident),
            syn::GenericParam::Lifetime(_) => None,
        })
        .collect();
    let turbofish = (!turbofish.is_empty()).then(|| quote!(::<#(#turbofish),*>));
    let marker = (!generics.params.is_empty()).then(|| {
        let parts = generics.params.iter().map(|p| match p {
            syn::GenericParam::Type(t) => {
                let t = &t.ident;
                quote!(#t)
            }
            syn::GenericParam::Lifetime(l) => {
                let l = &l.lifetime;
                quote!(&#l ())
            }
            syn::GenericParam::Const(c) => {
                let c = &c.ident;
                quote!([(); #c])
            }
        });
        quote!(::core::marker::PhantomData<fn() -> (#(#parts,)*)>)
    });
    (turbofish, marker)
}

// `ty` holds a reference or a lifetime.
fn borrows(ty: &Type) -> bool {
    fn walk(t: TokenStream2) -> bool {
        t.into_iter().any(|t| match t {
            TokenTree::Punct(p) => p.as_char() == '&' || p.as_char() == '\'',
            TokenTree::Group(g) => walk(g.stream()),
            _ => false,
        })
    }
    walk(quote!(#ty))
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
            error("fn a(bind p: T) { stretch }"),
            "props, flags, `.method(..)`s, events and `cell.` options come inside an element or field"
        );
        assert_eq!(
            error("fn a(bind p: T) { .label(1, 2) }"),
            "props, flags, `.method(..)`s, events and `cell.` options come inside an element or field"
        );
        assert_eq!(
            error("fn a(bind p: T) { for i in p.l [make: 1] { i.x } }"),
            "`make` needs `append: label`"
        );
        assert_eq!(
            error("fn a(bind p: T) { p.x { cell.width } }"),
            "`cell.width` takes a value"
        );
        assert_eq!(
            error("fn a(bind p: T) { Table(\"A\") { p.x } }"),
            "`Table` takes no arguments: headings come from the first row's fields or `headings: [..]`"
        );
    }

    #[test]
    fn a_broken_item_leaves_the_others_expanded() {
        let input: Input = syn::parse_str("kit = k::K; core = c; fn a(bind p: T) { Row(,), p.x }").expect("parses");
        let out = expand(&input).to_string();
        assert!(out.contains("compile_error"));
        assert!(out.contains(". x") && out.contains("fn a"));
    }

    #[test]
    fn events_need_actions_and_expressions_end_with_commas() {
        assert_eq!(
            error("fn a(bind p: T) { B { clicked => 1 } }"),
            "events need actions: declare `-> Action` on the layout fn"
        );
        assert_eq!(error("fn a(bind p: T) -> u8 { B { clicked => 1 } p.x p.y }"), "");
        assert_eq!(
            error("fn a(bind p: T) { B { gap: 1 p.x } }"),
            "expected `,` after an expression"
        );
        assert_eq!(
            error("fn a(bind p: T, o: &u8 = &1) {}"),
            "a prop with a default takes an owned type"
        );
        assert_eq!(
            error("fn a(bind p: T) { for (i, h, x) in p.l { i.x } }"),
            "a list item binds `x` or `(x, item)`"
        );
    }

    #[test]
    fn calls_scope_by_their_first_argument() {
        let out = |src: &str| {
            let input: Input = syn::parse_str(&format!("kit = k::K; core = c; {src}")).expect("parses");
            expand(&input).to_string()
        };
        assert!(
            out("fn a(bind p: T) { b(1) }").contains("unbound"),
            "no scope: a layout over no value"
        );
        assert!(out("fn a(bind p: T) { c(p.x, 2) }").contains("nested"));
        assert!(out("fn a(n: u8) { Text(\"x\") }").contains("FormUi < '_ , '_ , k :: K , () >"));
    }

    #[test]
    fn list_parts_take_a_list_field_and_an_item_handle() {
        assert_eq!(
            error("fn a(bind p: T) { ListAdd(p) }"),
            "`ListAdd(p.list, label)` takes a list and a label"
        );
        assert_eq!(
            error("fn a(bind p: T) { ListAdd(q.x, \"Add\") }"),
            "expected a list field `p.list`"
        );
        assert_eq!(
            error("fn a(bind p: T) { Controls(1) }"),
            "`Controls(item)` takes a list item handle"
        );
        let twice = syn::parse_str::<Input>("kit = k::K; core = c; fn a(bind p: T, context c: C, context d: D) {}");
        assert_eq!(
            twice.err().map(|e| e.to_string()).as_deref(),
            Some("one `context` param per layout")
        );
    }

    #[test]
    fn generics_and_contexts_reach_the_fn_and_its_props() {
        let input: Input =
            syn::parse_str("kit = k::K; core = c; fn a<T: X>(bind p: T, context s: S, n: u8 = 1) where T: Y { ..p }")
                .expect("parses");
        let out = expand(&input).to_string();
        assert!(out.contains("struct AProps < T : X > where T : Y"), "{out}");
        assert!(out.contains("a_with :: < T >"), "{out}");
        assert!(out.contains("let s : & S = c :: form :: FormUi :: context"), "{out}");
    }

    #[test]
    fn sets_name_fields_of_the_bound_value() {
        assert_eq!(error("fn a(bind p: T) { p.x { clicked => set p.x = 1, } }"), "");
        assert_eq!(
            error("fn a(bind p: T) { p.x { clicked => { set p.x = 1; set p.y = 2; } } }"),
            ""
        );
        assert_eq!(
            error("fn a(bind p: T) { p.x { clicked => set q.x = 1, } }"),
            "`set` takes a field of `p`: `set p.field = ..`"
        );
    }

    // One item per line, so a changed expansion diffs by line.
    fn lines(tokens: &str) -> String {
        let mut out = String::new();
        for c in tokens.chars() {
            out.push(c);
            if matches!(c, ';' | '{' | '}') {
                out.push('\n');
            }
        }
        out
    }

    // The grammar is frozen: a corpus change or an expansion change is deliberate, rewritten with
    // `UPDATE_VIEW_SNAPSHOT=1 cargo test -p egui_mineral_macros --features view`.
    #[test]
    fn the_grammar_corpus_expands_as_pinned() {
        let input: Input = syn::parse_str(include_str!("view_pin/corpus.view")).expect("the corpus parses");
        assert!(input.errors.is_empty(), "the corpus is valid view! input");
        let expanded = lines(&expand(&input).to_string());
        let pinned = concat!(env!("CARGO_MANIFEST_DIR"), "/src/view_pin/expansion.txt");
        if std::env::var_os("UPDATE_VIEW_SNAPSHOT").is_some() {
            std::fs::write(pinned, &expanded).expect("writes the pin");
        }
        let want = std::fs::read_to_string(pinned).unwrap_or_default();
        assert!(
            want == expanded,
            "view! expands differently from src/view_pin/expansion.txt; rerun with UPDATE_VIEW_SNAPSHOT=1 if intended"
        );
    }
}
