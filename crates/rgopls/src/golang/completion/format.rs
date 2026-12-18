//! The item of a candidate: its label, text, detail and kind. gopls's `format.go`, with its `NewSignature`,
//! `FormatType` and `FormatVarType`.

use gosyntax::ast::{Expr, Node, Pos};
use gosyntax::literal::quote;
use gotypes::{
    Info, ObjKind, Qualifier, Signature, Type, TypeId, VarKind, default_type, is_interface,
    is_type_param, type_string, under,
};

use super::builtin::signature as builtin_signature;
use super::candidate::{Candidate, MadeKind, Mod, Obj};
use super::candidate::{in_universe, is_type_name, made_obj, name_of, real, type_of_obj};
use super::deep::push_type_param_names;
use super::docs::documented;
use super::snippet::Builder;
use super::snippet::function_call_snippet;
use super::types::{is_slice, signature_of};
use super::{Completer, Item, Kind, LabelDetails, Switches};

/// gopls writes the type of a field from its declaration.
const INVALID_FIELD: &str = "rgopls: completion of fields whose type is invalid is not built yet";
/// gopls leaves out the type parameters it can infer from a call.
const GENERIC_CALL: &str = "rgopls: completion of calls of generic functions is not built yet";

/// What a function shows: gopls's `signature`.
#[derive(Debug, Default)]
pub struct FuncText {
    /// Each type parameter and its constraint.
    pub tparams: Vec<String>,
    /// Each parameter, with its name where it has one.
    pub params: Vec<String>,
    /// Each result, with its name where it has one.
    pub results: Vec<String>,
    /// Whether the results go in parentheses.
    pub result_parens: bool,
}

impl FuncText {
    /// The parameters and results: gopls's `signature.Format`.
    pub fn format(&self) -> String {
        let mut out = String::from("(");
        out.push_str(&self.params.join(", "));
        out.push(')');
        if !self.results.is_empty() {
            out.push(' ');
        }
        if self.result_parens {
            out.push('(');
        }
        out.push_str(&self.results.join(", "));
        if self.result_parens {
            out.push(')');
        }
        out
    }
}

/// The parts of the label of an item of the kind `kind`: gopls's
/// `labelDetails`.
pub fn label_details(kind: Kind, detail: &str, description: &str) -> Option<LabelDetails> {
    let detail = if matches!(kind, Kind::Function | Kind::Method) {
        detail.strip_prefix("func").unwrap_or(detail).to_owned()
    } else if kind == Kind::Module || detail.is_empty() {
        String::new()
    } else {
        format!(" {detail}")
    };
    if detail.is_empty() && description.is_empty() {
        return None;
    }
    Some(LabelDetails {
        detail,
        description: description.to_owned(),
    })
}

/// The text of `typ` as the file writes it.
pub(super) fn type_text(c: &Completer<'_>, typ: Option<TypeId>) -> String {
    type_string(c.store, typ, c.spelling())
}

/// The item of `cand`, if the prefix matches it and, below other
/// candidates, it is among the best: gopls's `item`.
pub(super) fn item(c: &mut Completer<'_>, cand: &Candidate) -> Option<Item> {
    let matched = c.matcher.score(&cand.name);
    if matched <= 0.0 {
        return None;
    }
    let score = cand.score * f64::from(matched);
    if !cand.path.is_empty() && !c.deep.is_high_score(score) {
        return None;
    }
    let obj = cand.obj;
    if in_universe(c, obj) {
        return builtin_item(c, cand, score);
    }
    let typ = type_of_obj(c, obj);
    let mut label = cand.name.clone();
    let mut detail = match made_obj(c, obj).and_then(|made| made.stands_for.as_ref()) {
        Some(stand_in) => stand_in.type_text.clone(),
        None if typ.is_some() => type_text(c, typ),
        None => String::new(),
    };
    if is_type_name(c, obj)
        && let Some(typ) = typ
    {
        push_generic_params(c, typ, &mut label);
    }
    let mut insert = label.clone();
    let mut snip = Builder::default();
    snip.text(&insert);
    let kind = kind_and_detail(c, obj, typ, &mut detail);
    let mut prefix = mods_prefix(&cand.mods);
    let mut suffix = mods_suffix(c, cand, typ, &mut snip, &mut detail);
    let mut label_detail = detail.clone();
    if let Some(to) = cand.convert_to {
        let (before, after) = conversion(c, to);
        prefix.insert_str(0, &before);
        suffix.push_str(&after);
    }
    let edits = surround_text(c, (prefix, suffix), &mut insert, &mut snip);
    strip_untyped(&mut detail);
    strip_untyped(&mut label_detail);
    if !cand.detail.is_empty() {
        detail.clone_from(&cand.detail);
        label_detail.clone_from(&cand.detail);
    }
    let item = Item {
        label,
        insert_text: insert,
        snippet: Some(snip.finish()),
        detail,
        label_details: label_details(kind, &label_detail, ""),
        kind,
        score,
        depth: cand.path.len(),
        documentation: String::new(),
        documented: documented(c, obj),
        deprecated: false,
        edits,
        is_slice: typ.is_some_and(|t| is_slice(c.store, t)),
    };
    Some(item)
}

/// Adds the type parameters of the generic type `typ` to the label of
/// its name where the place wants them.
fn push_generic_params(c: &Completer<'_>, typ: TypeId, label: &mut String) {
    if want_type_params(c) && matches!(c.store.types.get(typ), Type::Named(_) | Type::Alias(_)) {
        let tparams = gotypes::type_params(c.store, typ);
        push_type_param_names(c, label, tparams);
    }
}

/// Writes `prefix` before the text and the snippet, or as an edit
/// before the selector around the place, and `suffix` after them.
fn surround_text(
    c: &Completer<'_>,
    (prefix, suffix): (String, String),
    insert: &mut String,
    snip: &mut Builder,
) -> Vec<(Pos, String)> {
    let mut edits = Vec::new();
    if !prefix.is_empty() {
        if let Some(at) = enclosing_selector(c) {
            edits.push((at, prefix));
        } else {
            insert.insert_str(0, &prefix);
            snip.prepend(&prefix);
        }
    }
    if !suffix.is_empty() {
        insert.push_str(&suffix);
        snip.text(&suffix);
    }
    edits
}

/// Drops `untyped ` from the start of `detail`.
fn strip_untyped(detail: &mut String) {
    if detail.starts_with("untyped ") {
        detail.drain(.."untyped ".len());
    }
}

/// What the modifiers `mods` write before the candidate.
fn mods_prefix(mods: &[Mod]) -> String {
    let mut prefix = String::new();
    for m in mods {
        let before = match m {
            Mod::Reference => "&",
            Mod::Dereference => "*",
            Mod::ChanRead => "<-",
            Mod::SliceType
            | Mod::ArrayType(_)
            | Mod::Invoke
            | Mod::TakeSlice
            | Mod::TakeDotDotDot
            | Mod::Index => continue,
        };
        prefix.insert_str(0, before);
    }
    prefix
}

/// What the modifiers of `cand`, whose type is `typ`, write after it:
/// the call, written into the snippet with the detail of the function
/// called, then a slice or `...`. An index goes into the snippet alone.
fn mods_suffix(
    c: &mut Completer<'_>,
    cand: &Candidate,
    typ: Option<TypeId>,
    snip: &mut Builder,
    detail: &mut String,
) -> String {
    let mut suffix = String::new();
    let mut func_type = typ;
    for m in &cand.mods {
        match m {
            Mod::Invoke => {
                if let Some(sig) = func_type.and_then(|t| signature_of(c.store, t)) {
                    invoke(c, sig, snip, detail, &mut func_type);
                }
                if !c.opts.has(Switches::SNIPPETS) {
                    break;
                }
            }
            Mod::TakeSlice => suffix.push_str("[:]"),
            Mod::TakeDotDotDot => suffix.push_str("..."),
            Mod::Index => {
                snip.text("[");
                snip.placeholder("");
                snip.text("]");
            }
            Mod::Reference
            | Mod::Dereference
            | Mod::ChanRead
            | Mod::SliceType
            | Mod::ArrayType(_) => {}
        }
    }
    suffix
}

/// Writes the call of a function of signature `sig` into `snip` and its
/// type into `detail`, and makes `func_type` the type of its result
/// where it has one result.
fn invoke(
    c: &mut Completer<'_>,
    sig: Signature,
    snip: &mut Builder,
    detail: &mut String,
    func_type: &mut Option<TypeId>,
) {
    let text = func_text(c, sig);
    if !sig.tparams.is_empty() {
        c.refuse(GENERIC_CALL);
    }
    function_call_snippet(c, "", &[], &text.params, snip);
    if let [result] = c.store.types.vars(sig.results) {
        *func_type = c.store.objects.get(*result).and_then(|o| o.typ);
    }
    *detail = format!("func{}", text.format());
}

/// The kind of the item of `obj`, whose type is `typ`, and its
/// detail where that is not the text of the type.
fn kind_and_detail(
    c: &mut Completer<'_>,
    obj: Obj,
    typ: Option<TypeId>,
    detail: &mut String,
) -> Kind {
    if let Some(made) = made_obj(c, obj) {
        return match made.kind {
            MadeKind::TypeName => format_type(c, typ, detail),
            MadeKind::Var => Kind::Variable,
        };
    }
    let Some(object) = real(c, obj) else {
        return Kind::Text;
    };
    match object.kind {
        ObjKind::TypeName => format_type(c, typ, detail),
        ObjKind::Const(_) => Kind::Constant,
        ObjKind::Var { kind, .. } => {
            let field = kind == VarKind::Field;
            if typ.is_some_and(|t| matches!(c.store.types.get(t), Type::Struct(_))) {
                "struct{...}".clone_into(detail);
            } else if field {
                *detail = var_type_text(c, typ);
            }
            if field { Kind::Field } else { Kind::Variable }
        }
        ObjKind::Func { .. } => {
            let method = typ
                .and_then(|t| signature_of(c.store, t))
                .is_some_and(|sig| sig.recv.is_some());
            if method { Kind::Method } else { Kind::Function }
        }
        ObjKind::PkgName { imported } => {
            let path = gotypes::path(c.store, imported);
            *detail = quote(path);
            Kind::Module
        }
        ObjKind::Label { .. } => {
            "label".clone_into(detail);
            Kind::Constant
        }
        ObjKind::Builtin(_) | ObjKind::Nil => Kind::Text,
    }
}

/// The detail and kind of a type name of type `typ`: gopls's
/// `FormatType`.
fn format_type(c: &Completer<'_>, typ: Option<TypeId>, detail: &mut String) -> Kind {
    let store = c.store;
    let Some(u) = typ.and_then(|t| under(store, t)) else {
        *detail = type_text(c, None);
        return Kind::Class;
    };
    if is_interface(store, u) {
        "interface{...}".clone_into(detail);
        Kind::Interface
    } else if matches!(store.types.get(u), Type::Struct(_)) {
        "struct{...}".clone_into(detail);
        Kind::Struct
    } else {
        *detail = type_text(c, Some(u));
        Kind::Class
    }
}

/// The text of the type `typ` of a field or parameter: gopls's
/// `FormatVarType`, which reads the declaration where the type is
/// invalid.
fn var_type_text(c: &mut Completer<'_>, typ: Option<TypeId>) -> String {
    let text = type_text(c, typ);
    if text.contains("invalid type") && !typ.is_some_and(|t| is_type_param(c.store, t)) {
        c.refuse(INVALID_FIELD);
    }
    text
}

/// What a function of signature `sig` shows: gopls's
/// `NewSignature`.
pub(super) fn func_text(c: &mut Completer<'_>, sig: Signature) -> FuncText {
    let store = c.store;
    let mut text = FuncText::default();
    for &tparam in sig.tparams.of(&store.types.pools().types) {
        if let Type::TypeParam(param) = store.types.get(tparam) {
            text.tparams.push(format!(
                "{} {}",
                gotypes::name(store, param.obj),
                type_string(store, param.bound, Qualifier::Path)
            ));
        }
    }
    let params = store.types.vars(sig.params);
    let last = params.len().saturating_sub(1);
    for (i, &param) in params.iter().enumerate() {
        let object = store.objects.get(param);
        let mut typ = var_type_text(c, object.and_then(|o| o.typ));
        if sig.variadic && i == last {
            typ = typ.replacen("[]", "...", 1);
        }
        text.params.push(named(gotypes::name(store, param), typ));
    }
    for (i, &result) in store.types.vars(sig.results).iter().enumerate() {
        if i >= 1 {
            text.result_parens = true;
        }
        let typ = var_type_text(c, store.objects.get(result).and_then(|o| o.typ));
        let name = gotypes::name(store, result);
        if !name.is_empty() && i == 0 {
            text.result_parens = true;
        }
        text.results.push(named(name, typ));
    }
    text
}

/// The prefix and suffix that convert to `to`: gopls's
/// `formatConversion`.
fn conversion(c: &Completer<'_>, to: TypeId) -> (String, String) {
    let store = c.store;
    let mut name = type_text(c, Some(to));
    let found = store.types.get(to);
    if matches!(found, Type::Pointer(_) | Type::Signature(_)) {
        name = format!("({name})");
    } else if let Type::Basic(basic) = found
        && basic.info().any(Info::UNTYPED)
    {
        name = type_text(c, Some(default_type(store, to)));
    }
    (format!("{name}("), ")".to_owned())
}

/// The item of a candidate of the universe: gopls's
/// `formatBuiltin`. Nothing for a built-in function that the builtin
/// file does not declare, as gopls drops the item it fails to make.
fn builtin_item(c: &Completer<'_>, cand: &Candidate, score: f64) -> Option<Item> {
    let name = name_of(c, cand.obj).to_owned();
    let mut item = Item::plain(name.clone(), name.clone(), Kind::Text, score);
    item.depth = cand.path.len();
    let Some(object) = real(c, cand.obj) else {
        return Some(item);
    };
    item.kind = match object.kind {
        ObjKind::Const(_) => Kind::Constant,
        ObjKind::Builtin(_) => {
            let file = c.sources.builtin.as_ref()?;
            let sig = builtin_signature(file, &name)?;
            item.detail = format!("func{}", sig.format());
            let mut snip = Builder::default();
            function_call_snippet(c, &name, &[], &sig.params, &mut snip);
            item.snippet = Some(snip.finish());
            Kind::Function
        }
        ObjKind::TypeName => {
            if object.typ.is_some_and(|t| is_interface(c.store, t)) {
                Kind::Interface
            } else {
                Kind::Class
            }
        }
        ObjKind::Nil => Kind::Variable,
        ObjKind::Var { .. }
        | ObjKind::Func { .. }
        | ObjKind::Label { .. }
        | ObjKind::PkgName { .. } => Kind::Text,
    };
    Some(item)
}

/// Whether the label of a generic type gets its type parameters:
/// gopls's `wantTypeParams`, true in the receiver of a method.
fn want_type_params(c: &Completer<'_>) -> bool {
    let tree = c.tree();
    let Some(&first) = c.path.first() else {
        return false;
    };
    let start = tree.pos(first);
    for (i, &node) in c.path.iter().enumerate() {
        if let Node::Decl(decl) = node
            && let gosyntax::ast::Decl::Func(func) = decl.kind()
        {
            let recv = tree.get(func).recv;
            return i > 0 && recv.is_some_and(|recv| start < tree.end(Node::FieldList(recv)));
        }
    }
    false
}

/// Where the selector around the place starts, if the place is in
/// one: gopls's `enclosingSelector`.
pub(super) fn enclosing_selector(c: &Completer<'_>) -> Option<Pos> {
    let tree = c.tree();
    let first = c.path.first()?;
    if let Node::Expr(x) = first
        && let Expr::Selector(_) = x.kind()
    {
        return Some(tree.pos(*first));
    }
    if let Node::Expr(x) = first
        && let Expr::Ident(_) = x.kind()
        && let Some(&Node::Expr(parent)) = c.path.get(1)
        && let Expr::Selector(sel) = parent.kind()
        && c.pos >= tree.get(tree.get(sel).sel).pos
    {
        return Some(tree.pos(Node::Expr(parent)));
    }
    None
}

/// A parameter or result as gopls writes it: the name, if any, then the
/// type.
fn named(name: &str, typ: String) -> String {
    if name.is_empty() {
        typ
    } else {
        format!("{name} {typ}")
    }
}
