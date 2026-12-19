//! The place in its syntax: the function and composite literal around
//! it, the types the checker recorded, and the chains of objects
//! before it.

use gocheck::TypeAndValue;
use gosyntax::ast::{
    BlockStmt, CompositeLit, Decl, Expr, ExprId, Id, Ident, KeyValueExpr, Node, Pos, Stmt, StmtId,
    Tree,
};
use gosyntax::token::Token;
use gotypes::{Basic, ObjId, Signature, Type, TypeId, under};

use super::Completer;
use super::candidate::Obj;
use super::types::signature_of;
use crate::golang::objects::unpointer;

/// The function around the place: gopls's `funcInfo`.
#[derive(Clone, Copy, Debug)]
pub struct FuncInfo {
    /// Its type.
    pub sig: Signature,
    /// Its body.
    pub body: Option<Id<BlockStmt>>,
}

/// The composite literal around the place: gopls's `compLitInfo`.
#[derive(Clone, Copy, Debug)]
pub struct LitInfo {
    /// The literal.
    pub cl: Id<CompositeLit>,
    /// What is under its type, through a pointer.
    pub cl_type: TypeId,
    /// The key and value the place is in, if any.
    pub kv: Option<Id<KeyValueExpr>>,
    /// Whether the place is in a key.
    pub in_key: bool,
    /// Whether the place may be in the name of a field.
    pub maybe_in_field_name: bool,
}

impl LitInfo {
    /// Whether the place wants names of fields: gopls's
    /// `wantStructFieldCompletions`.
    pub fn wants_fields(self, store: &gotypes::Store) -> bool {
        matches!(store.types.get(self.cl_type), Type::Struct(_))
            && (self.in_key || self.maybe_in_field_name)
    }
}

/// What the checker recorded for `x`: Go's `Info.Types[x]`.
pub(super) fn tv<'c>(c: &'c Completer<'_>, x: ExprId) -> Option<TypeAndValue<'c>> {
    c.info.type_of(x)
}

/// The object `id` declares or uses: Go's `Info.ObjectOf`.
pub(super) fn object_of(c: &Completer<'_>, id: Id<Ident>) -> Option<ObjId> {
    crate::golang::objects::object_of(c.info, id)
}

/// The type of `x`: Go's `Info.TypeOf`.
pub(super) fn type_of(c: &Completer<'_>, x: ExprId) -> Option<TypeId> {
    if let Some(tv) = tv(c, x) {
        return Some(tv.typ);
    }
    let Expr::Ident(id) = x.kind() else {
        return None;
    };
    c.store.objects.get(object_of(c, id)?)?.typ
}

/// Whether the node `node` holds the place, ends included.
pub(super) fn holds<N: Into<Node>>(c: &Completer<'_>, node: N, pos: Pos) -> bool {
    let node = node.into();
    let tree = c.tree();
    tree.pos(node) <= pos && pos <= tree.end(node)
}

/// The index of the expression of `list` that holds `pos`, or the
/// length of the list: gopls's `exprAtPos`.
pub(super) fn expr_at(c: &Completer<'_>, list: &[ExprId], pos: Pos) -> usize {
    list.iter()
        .position(|&x| holds(c, x, pos))
        .unwrap_or(list.len())
}

/// The types of the variables of a tuple.
pub(super) fn var_types(c: &Completer<'_>, tuple: Option<TypeId>) -> Vec<Option<TypeId>> {
    let vars = c.store.types.vars(tuple);
    vars.iter()
        .map(|&var| {
            let o = c.store.objects.get(var)?;
            o.typ
        })
        .collect()
}

/// The function around the place: gopls's `enclosingFunction`.
pub(super) fn enclosing_function(c: &Completer<'_>) -> Option<FuncInfo> {
    let tree = c.tree();
    for &node in &c.path {
        match node {
            Node::Decl(decl) => {
                let Decl::Func(id) = decl.kind() else {
                    continue;
                };
                let func = tree.get(id);
                let Some(obj) = c.info.def(func.name).and_then(gocheck::Declared::object) else {
                    continue;
                };
                let sig = signature_of(c.store, c.store.objects.get(obj)?.typ?)?;
                return Some(FuncInfo {
                    sig,
                    body: func.body,
                });
            }
            Node::Expr(x) => {
                let Expr::FuncLit(id) = x.kind() else {
                    continue;
                };
                let Some(tv) = tv(c, x) else {
                    continue;
                };
                let Type::Signature(at) = c.store.types.get(tv.typ) else {
                    return None;
                };
                return Some(FuncInfo {
                    sig: c.store.types.signature(at),
                    body: Some(tree.get(id).body),
                });
            }
            Node::Stmt(_)
            | Node::Spec(_)
            | Node::Field(_)
            | Node::FieldList(_)
            | Node::Comment(_)
            | Node::CommentGroup(_)
            | Node::File => {}
        }
    }
    None
}

/// Whether `node` ends the search for what is expected: gopls's
/// `breaksExpectedTypeInference`.
pub(super) fn breaks_inference(c: &Completer<'_>, node: Node, pos: Pos) -> bool {
    let tree = c.tree();
    let Node::Expr(x) = node else {
        return false;
    };
    if let Expr::CompositeLit(id) = x.kind() {
        return tree.get(id).ty.is_none_or(|ty| !holds(c, ty, pos));
    }
    if let Expr::Call(id) = x.kind() {
        return !holds(c, tree.get(id).fun, pos);
    }
    matches!(x.kind(), Expr::FuncLit(_) | Expr::Index(_) | Expr::Slice(_))
}

/// The composite literal around `pos` from the nodes `path` out:
/// gopls's `enclosingCompositeLiteral`.
pub(super) fn enclosing_composite_literal(
    c: &Completer<'_>,
    path: &[Node],
    pos: Pos,
) -> Option<LitInfo> {
    let tree = c.tree();
    for &node in path {
        if let Node::Expr(x) = node
            && let Expr::CompositeLit(id) = x.kind()
        {
            let lit = tree.get(id);
            if lit.lbrace < pos && pos <= lit.rbrace {
                return literal_info(c, x, id, pos);
            }
            continue;
        }
        if breaks_inference(c, node, pos) {
            return None;
        }
    }
    None
}

/// What the literal `x` says of `pos`, which is in its braces.
fn literal_info(c: &Completer<'_>, x: ExprId, id: Id<CompositeLit>, pos: Pos) -> Option<LitInfo> {
    let tree = c.tree();
    let tv = tv(c, x)?;
    let cl_type = under(c.store, unpointer(c.store, tv.typ))?;
    let lit = tree.get(id);
    let elts = tree.list(lit.elts);
    let mut info = LitInfo {
        cl: id,
        cl_type,
        kv: None,
        in_key: false,
        maybe_in_field_name: false,
    };
    let mut expr = None;
    let mut has_keys = false;
    for &el in elts {
        if holds(c, el, pos) {
            expr = Some(el);
        }
        if let Expr::KeyValue(kv) = el.kind() {
            has_keys = true;
            if expr == Some(el) {
                info.kv = Some(kv);
                break;
            }
        }
    }
    if let Some(kv) = info.kv {
        info.in_key = pos <= tree.get(kv).colon;
    } else if has_keys {
        info.in_key = true;
    } else {
        without_keys(c, &mut info, elts.len(), expr);
    }
    Some(info)
}

/// What a literal of `count` elements without keys says of the place,
/// which is in the element `expr`, if any.
fn without_keys(c: &Completer<'_>, info: &mut LitInfo, count: usize, expr: Option<ExprId>) {
    let found = c.store.types.get(info.cl_type);
    if matches!(found, Type::Struct(_)) {
        info.maybe_in_field_name = match count {
            0 => true,
            1 => expr.is_some_and(|x| matches!(x.kind(), Expr::Ident(_))),
            _ => false,
        };
    } else if matches!(found, Type::Map(_)) {
        info.in_key = true;
    }
}

/// The type an element of the literal `info` at `pos` should have:
/// gopls's `expectedCompositeLiteralType`.
pub(super) fn composite_literal_type(c: &Completer<'_>, info: LitInfo, pos: Pos) -> Option<TypeId> {
    let tree = c.tree();
    let found = c.store.types.get(info.cl_type);
    let index = Basic::UntypedInt.id();
    if let Type::Slice(elem) = found {
        return Some(if info.in_key { index } else { elem });
    }
    if let Type::Array(array) = found {
        return Some(if info.in_key { index } else { array.elem });
    }
    if let Type::Map(map) = found {
        return Some(if info.in_key { map.key } else { map.elem });
    }
    let Type::Struct(strukt) = found else {
        return None;
    };
    if info.in_key {
        return None;
    }
    let fields = strukt.fields.of(&c.store.types.pools().objs);
    let field_type = |field: ObjId| c.store.objects.get(field)?.typ;
    if let Some(kv) = info.kv {
        let Expr::Ident(key) = tree.get(kv).key.kind() else {
            return None;
        };
        let name = tree.get(key).name(c.src());
        let field = fields
            .iter()
            .find(|&&field| gotypes::name(c.store, field).as_bytes() == name)?;
        return field_type(*field);
    }
    let elts = tree.list(tree.get(info.cl).elts);
    let &field = fields.get(expr_at(c, elts, pos))?;
    field_type(field)
}

/// The name `x` is, or the name after the dot of the selector `x` is.
pub(super) fn named_by(tree: &Tree, x: ExprId) -> Option<Id<Ident>> {
    if let Expr::Ident(id) = x.kind() {
        Some(id)
    } else if let Expr::Selector(sel) = x.kind() {
        Some(tree.get(sel).sel)
    } else {
        None
    }
}

/// The type a call converts to, where its function names a type:
/// gopls's `typeConversion`.
pub(super) fn type_conversion(c: &Completer<'_>, fun: ExprId) -> Option<TypeId> {
    let id = named_by(c.tree(), fun)?;
    let object = c.store.objects.get(object_of(c, id)?)?;
    matches!(object.kind, gotypes::ObjKind::TypeName).then_some(object.typ)?
}

/// The type a value of `var x T = ‸` should have: gopls's
/// `expectedValueSpecType`.
pub(super) fn value_spec_type(
    c: &Completer<'_>,
    id: Id<gosyntax::ast::ValueSpec>,
) -> Option<TypeId> {
    let ty = c.tree().get(id).ty?;
    (c.pos > c.tree().end(ty)).then(|| type_of(c, ty))?
}

/// The type a value sent on a channel should have: gopls's
/// `expectedSendStmtType`.
pub(super) fn send_type(c: &Completer<'_>, id: Id<gosyntax::ast::SendStmt>) -> Option<TypeId> {
    let send = c.tree().get(id);
    if c.pos <= send.arrow.plus(1) {
        return None;
    }
    let tv = tv(c, send.chan)?;
    let Type::Chan(chan) = c.store.types.get(under(c.store, tv.typ)?) else {
        return None;
    };
    Some(chan.elem)
}

/// The type of the left side the place is assigned to, and the types
/// of the left sides.
pub type Assigned = (Option<TypeId>, Vec<Option<TypeId>>);

/// The type of the left side the place is assigned to and the
/// types of the left sides: gopls's `expectedAssignStmtTypes`.
pub(super) fn assign_types(c: &Completer<'_>, id: Id<gosyntax::ast::AssignStmt>) -> Assigned {
    let tree = c.tree();
    let assign = tree.get(id);
    if c.pos <= assign.tok_pos {
        return (None, Vec::new());
    }
    let (lhs, rhs) = (tree.list(assign.lhs), tree.list(assign.rhs));
    let at = expr_at(c, rhs, c.pos).min(lhs.len().saturating_sub(1));
    let obj_type = lhs.get(at).and_then(|&x| tv(c, x)).map(|tv| tv.typ);
    let assignees = if rhs.len() <= 1 {
        lhs.iter().map(|&x| type_of(c, x)).collect()
    } else {
        vec![lhs.get(at).and_then(|&x| type_of(c, x))]
    };
    (obj_type, assignees)
}

/// The type of the result at the place of a `return`: gopls's
/// `expectedReturnStmtType`.
pub(super) fn return_type(
    c: &Completer<'_>,
    sig: Signature,
    id: Id<gosyntax::ast::ReturnStmt>,
) -> Option<TypeId> {
    let results = var_types(c, sig.results);
    let at = expr_at(c, c.tree().list(c.tree().get(id).results), c.pos);
    results.get(at).copied().flatten()
}

/// The `switch` of the case clause `clause` whose expressions hold
/// the place, from the nodes `path` above it: gopls's
/// `findSwitchStmt`.
pub(super) fn find_switch(
    c: &Completer<'_>,
    path: &[Node],
    clause: Id<gosyntax::ast::CaseClause>,
) -> Option<StmtId> {
    let tree = c.tree();
    if expr_at(c, tree.list(tree.get(clause).list), c.pos) >= tree.get(clause).list.len() {
        return None;
    }
    let (Some(&Node::Stmt(block)), Some(&Node::Stmt(switch))) = (path.first(), path.get(1)) else {
        return None;
    };
    if !matches!(block.kind(), Stmt::Block(_)) {
        return None;
    }
    matches!(switch.kind(), Stmt::Switch(_) | Stmt::TypeSwitch(_)).then_some(switch)
}

/// The objects of a chain of selectors and calls without arguments,
/// the first first: gopls's `objChain`.
pub(super) fn obj_chain(c: &Completer<'_>, x: ExprId) -> Vec<Obj> {
    let tree = c.tree();
    let mut objs = Vec::new();
    let mut at = Some(x);
    while let Some(x) = at {
        if let Expr::Call(id) = x.kind() {
            let call = tree.get(id);
            if !call.args.is_empty() {
                return Vec::new();
            }
            at = Some(call.fun);
            continue;
        }
        let Some(obj) = named_by(tree, x).and_then(|name| object_of(c, name)) else {
            return Vec::new();
        };
        objs.push(Obj::Real(obj));
        at = if let Expr::Selector(id) = x.kind() {
            Some(tree.get(id).x)
        } else {
            None
        };
    }
    objs.reverse();
    objs
}

/// Whether the place is in a `const` declaration: gopls's
/// `inConstDecl`.
pub(super) fn in_const_decl(c: &Completer<'_>) -> bool {
    c.path.iter().any(|&node| {
        matches!(node, Node::Decl(decl) if matches!(decl.kind(), Decl::Gen(id) if c.tree().get(id).tok == Token::Const))
    })
}

/// The expressions of the case clauses of the switch body `body`
/// but the one that holds the place.
pub(super) fn other_cases<'c>(
    c: &'c Completer<'_>,
    body: Id<BlockStmt>,
) -> impl Iterator<Item = ExprId> + 'c {
    let tree = c.tree();
    let pos = c.pos;
    tree.list(tree.get(body).list)
        .iter()
        .filter_map(|stmt| {
            if let Stmt::Case(clause) = stmt.kind() {
                Some(tree.list(tree.get(clause).list))
            } else {
                None
            }
        })
        .flatten()
        .copied()
        .filter(move |&case| !(tree.pos(case) < pos && pos <= tree.end(case)))
}
