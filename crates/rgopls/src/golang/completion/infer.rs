//! What candidates should be at the place: gopls's
//! `candidateInference` and `expectedCandidate`.

use gosyntax::ast::{
    BinaryExpr, CallExpr, CaseClause, Expr, ExprId, Id, Node, RangeStmt, Spec, Stmt, StmtId,
};
use gosyntax::token::Token;
use gotypes::{Basic, ObjId, Signature, Type, TypeId};

use super::Completer;
use super::builtin::{builtin_arg_kind, builtin_arg_type};
use super::candidate::in_universe;
use super::candidate::{Mod, Obj};
use super::place::{
    assign_types, breaks_inference, composite_literal_type, expr_at, find_switch, holds, obj_chain,
    object_of, other_cases, return_type, send_type, tv, type_conversion, value_spec_type,
    var_types,
};
use super::printf::printf_arg_kind;
use super::typeargs::{REVERSE, expected_key, expected_result_types, expected_type_arg};
use super::typenames::TypeNames;
use super::typenames::expect_type_name;
use super::types::{Kinds, deslice};

/// An object whose candidates score less, by the chain of objects that
/// names it: gopls's `penalizedObj`.
#[derive(Clone, Debug)]
pub struct Penalized {
    /// The chain, as `a.b.c`.
    pub chain: Vec<Obj>,
    /// How much less, from 0 to 1.
    pub penalty: f64,
}

/// The types the results of a call at the place are assigned to:
/// gopls's `assignees` and `variadicAssignees`.
#[derive(Clone, Debug, Default)]
pub struct Assignees {
    /// The types, in order.
    pub types: Vec<Option<TypeId>>,
    /// Whether the last of them is variadic.
    pub variadic: bool,
}

/// What candidates should be: gopls's `candidateInference`.
#[derive(Clone, Debug, Default)]
pub struct Inference {
    /// The type expected.
    pub obj_type: Option<TypeId>,
    /// The kinds of type expected where there is no type.
    pub obj_kind: Kinds,
    /// Whether the candidate may be the slice of a variadic parameter.
    pub variadic: bool,
    /// How the candidate is changed where it is written.
    pub modifiers: Vec<Mod>,
    /// A type the candidate should convert to.
    pub convertible_to: Option<TypeId>,
    /// Whether the candidate must have the type exactly.
    pub needs_exact_type: bool,
    /// What a type name should be.
    pub type_name: TypeNames,
    /// The types a call's results are assigned to.
    pub assignees: Assignees,
    /// The objects that score less.
    pub penalized: Vec<Penalized>,
    /// The objects of the selector before the place.
    pub obj_chain: Vec<Obj>,
}

/// What candidates should be: gopls's `expectedCandidate`.
pub(super) fn expected_candidate(c: &mut Completer<'_>) -> Inference {
    let mut inf = Inference {
        type_name: expect_type_name(c),
        ..Inference::default()
    };
    if let Some(lit) = c.enclosing_lit {
        inf.obj_type = composite_literal_type(c, lit, c.pos);
    }
    let path = c.path.clone();
    let mut deferred = Vec::new();
    for (i, &node) in path.iter().enumerate() {
        match expected_at(c, &mut inf, &path, i, node) {
            Step::Next => {}
            Step::Stop | Step::Done => break,
            // gopls goes on with the next node and lets the
            // built-in decide when it returns, the outermost
            // first.
            Step::Builtin(obj, call) => deferred.push((obj, call)),
        }
    }
    for &(obj, call) in deferred.iter().rev() {
        inf = builtin_arg_type(c, obj, call, &inf);
        inf.obj_kind = builtin_arg_kind(c, obj, call);
    }
    inf
}

/// What the node `node`, the `i`th of `path`, says of what is
/// expected, and whether gopls looks further out.
fn expected_at(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    node: Node,
) -> Step {
    match node {
        Node::Expr(x) => expected_in_expr(c, inf, path, i, x),
        Node::Stmt(stmt) => expected_in_stmt(c, inf, path, i, stmt),
        Node::Spec(spec) => {
            if let Spec::Value(id) = spec.kind() {
                inf.obj_type = value_spec_type(c, id);
                return Step::Done;
            }
            Step::Next
        }
        Node::Decl(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::File => Step::Next,
    }
}

/// What an expression on the path says of what is expected.
fn expected_in_expr(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    x: ExprId,
) -> Step {
    let tree = c.tree();
    let pos = c.pos;
    let kind = x.kind();
    if let Expr::Binary(id) = kind {
        return expected_in_binary(c, inf, id);
    }
    if let Expr::Call(id) = kind {
        return expected_in_call(c, inf, i, id);
    }
    if let Expr::Slice(id) = kind {
        let slice = tree.get(id);
        if slice.lbrack < pos && pos <= slice.rbrack {
            inf.obj_type = Some(Basic::UntypedInt.id());
        }
        return Step::Done;
    }
    if let Expr::Index(id) = kind {
        expected_key(c, inf, path, i, id);
        return Step::Done;
    }
    if let Expr::IndexList(id) = kind {
        expected_type_arg(c, inf, path, i, id);
        return Step::Done;
    }
    if matches!(kind, Expr::Star(_)) {
        inf.modifiers.push(Mod::Dereference);
        return Step::Next;
    }
    if let Expr::Unary(id) = kind {
        let op = tree.get(id).op;
        if op == Token::And {
            inf.modifiers.push(Mod::Reference);
        } else if op == Token::Arrow {
            inf.modifiers.push(Mod::ChanRead);
        }
        return Step::Next;
    }
    if breaks_inference(c, Node::Expr(x), pos) {
        Step::Done
    } else {
        Step::Next
    }
}

/// What a statement on the path says of what is expected.
fn expected_in_stmt(
    c: &Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    stmt: StmtId,
) -> Step {
    match stmt.kind() {
        Stmt::Assign(id) => {
            let (obj_type, assignees) = assign_types(c, id);
            inf.obj_type = obj_type;
            inf.assignees.types = assignees;
            Step::Done
        }
        Stmt::Return(id) => {
            if let Some(func) = c.enclosing_func {
                inf.obj_type = return_type(c, func.sig, id);
            }
            Step::Done
        }
        Stmt::Send(id) => {
            if let Some(typ) = send_type(c, id) {
                inf.obj_type = Some(typ);
            }
            Step::Done
        }
        Stmt::Case(id) => expected_in_case(c, inf, path, i, id),
        Stmt::Range(id) => {
            expected_in_range(c, inf, id);
            Step::Done
        }
        Stmt::Defer(_) | Stmt::Go(_) => {
            inf.obj_kind = inf.obj_kind.and(Kinds::FUNC);
            Step::Done
        }
        Stmt::Bad(_)
        | Stmt::Decl(_)
        | Stmt::Empty(_)
        | Stmt::Labeled(_)
        | Stmt::Expr(_)
        | Stmt::IncDec(_)
        | Stmt::Branch(_)
        | Stmt::Block(_)
        | Stmt::If(_)
        | Stmt::Switch(_)
        | Stmt::TypeSwitch(_)
        | Stmt::Comm(_)
        | Stmt::Select(_)
        | Stmt::For(_) => Step::Next,
    }
}

/// What a call on the path says of what is expected.
fn expected_in_call(
    c: &mut Completer<'_>,
    inf: &mut Inference,
    i: usize,
    id: Id<CallExpr>,
) -> Step {
    let tree = c.tree();
    let call = tree.get(id);
    let pos = c.pos;
    if !(call.lparen < pos && pos <= call.rparen) {
        return Step::Next;
    }
    if let Some(typ) = type_conversion(c, call.fun) {
        inf.convertible_to = Some(typ);
        return Step::Stop;
    }
    let args = tree.list(call.args);
    if let Some(tv) = tv(c, call.fun)
        && let Type::Signature(at) = c.store.types.get(tv.typ)
    {
        let sig = c.store.types.signature(at);
        let params = c.store.types.vars(sig.params).len();
        if !sig.variadic && expr_at(c, args, pos) >= params {
            return Step::Done;
        }
        if sig
            .results
            .is_some_and(|results| crate::golang::hover::has_free(c.store, results))
        {
            let expected = expected_result_types(c, i);
            let results = c.store.types.vars(sig.results).len();
            if !expected.is_empty() && !sig.tparams.is_empty() && results == expected.len() {
                c.refuse(REVERSE);
            }
        }
        expected_call_param(c, inf, id, sig);
    }
    if let Expr::Ident(fun) = call.fun.kind()
        && let Some(obj) = object_of(c, fun)
        && in_universe(c, Obj::Real(obj))
    {
        return Step::Builtin(obj, id);
    }
    Step::Done
}

/// What a binary expression on the path says of what is expected:
/// the type of its other operand.
fn expected_in_binary(c: &Completer<'_>, inf: &mut Inference, id: Id<BinaryExpr>) -> Step {
    let tree = c.tree();
    let pos = c.pos;
    let binary = tree.get(id);
    let e = if pos < binary.op_pos {
        binary.y
    } else {
        binary.x
    };
    if let Some(tv) = tv(c, e) {
        if !matches!(binary.op, Token::Land | Token::Lor) {
            inf.obj_type = Some(tv.typ);
        }
        return Step::Stop;
    }
    Step::Next
}

/// What a case clause on the path says of what is expected: the type
/// of the tag of its `switch`, with the other cases scoring less.
fn expected_in_case(
    c: &Completer<'_>,
    inf: &mut Inference,
    path: &[Node],
    i: usize,
    id: Id<CaseClause>,
) -> Step {
    let tree = c.tree();
    let Some(switch) = find_switch(c, path.get(i + 1..).unwrap_or_default(), id) else {
        return Step::Done;
    };
    let Stmt::Switch(switch) = switch.kind() else {
        return Step::Done;
    };
    let switch = tree.get(switch);
    let Some(tv) = switch.tag.and_then(|tag| tv(c, tag)) else {
        return Step::Done;
    };
    inf.obj_type = Some(tv.typ);
    for case in other_cases(c, switch.body) {
        let chain = obj_chain(c, case);
        if !chain.is_empty() {
            inf.penalized.push(Penalized {
                chain,
                penalty: 0.1,
            });
        }
    }
    Step::Done
}

/// What a `range` on the path says of the kinds expected.
fn expected_in_range(c: &Completer<'_>, inf: &mut Inference, id: Id<RangeStmt>) {
    let tree = c.tree();
    let pos = c.pos;
    let range = tree.get(id);
    if holds(c, range.x, pos) {
        let mut kinds = inf
            .obj_kind
            .and(Kinds::SLICE)
            .and(Kinds::ARRAY)
            .and(Kinds::MAP)
            .and(Kinds::STRING);
        kinds = match (range.key, range.value) {
            (None, None) => kinds
                .and(Kinds::RANGE0_FUNC)
                .and(Kinds::RANGE1_FUNC)
                .and(Kinds::RANGE2_FUNC),
            (_, None) => kinds
                .and(Kinds::CHAN)
                .and(Kinds::RANGE1_FUNC)
                .and(Kinds::RANGE2_FUNC),
            _ => kinds.and(Kinds::RANGE2_FUNC),
        };
        inf.obj_kind = kinds;
    }
}

/// What is expected of the argument at the place of a call of a
/// function of the type `sig`: gopls's `expectedCallParamType`.
fn expected_call_param(c: &Completer<'_>, inf: &mut Inference, id: Id<CallExpr>, sig: Signature) {
    let tree = c.tree();
    let call = tree.get(id);
    let params = var_types(c, sig.params);
    let Some(&last) = params.last() else {
        return;
    };
    let args = tree.list(call.args);
    let at = expr_at(c, args, c.pos);
    if args.len() <= 1 && at == 0 {
        inf.assignees.types.extend(params.iter().copied());
        inf.assignees.variadic = sig.variadic;
    }
    inf.obj_type = if at >= params.len() {
        last
    } else {
        params.get(at).copied().flatten()
    };
    if sig.variadic && at + 1 >= params.len() && !call.ellipsis.is_valid() {
        inf.obj_type = inf.obj_type.and_then(|t| deslice(c.store, t));
        inf.variadic = at + 1 == params.len() && args.len() <= params.len();
        inf.obj_kind = inf.obj_kind.and(printf_arg_kind(c, id, at));
    }
    if let Some(typ) = inf.obj_type
        && let Type::TypeParam(param) = c.store.types.get(typ)
    {
        inf.obj_type = param.bound;
    }
}

/// What a node on the path tells `expectedCandidate` to do next.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Look at the next node out.
    Next,
    /// Stop looking, keeping what was found: Go's `break Nodes`.
    Stop,
    /// Return what was found.
    Done,
    /// Go on, and let the built-in called by the call decide at the
    /// end: Go's deferred `builtinArgType`.
    Builtin(ObjId, Id<CallExpr>),
}
