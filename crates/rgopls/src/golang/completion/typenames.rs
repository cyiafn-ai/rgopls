//! What a type name at the place should be: gopls's
//! `typeNameInference` and `expectTypeName`.

use gosyntax::ast::{ArrayType, CompositeLit, Expr, ExprId, Id, Node, Spec, SpecId, Stmt, StmtId};
use gosyntax::token::Token;
use gotypes::TypeId;

use super::Completer;
use super::candidate::Mod;
use super::place::{breaks_inference, find_switch, holds, other_cases, tv, type_of};

/// What a type name at the place should be: gopls's
/// `typeNameInference`.
#[derive(Clone, Debug, Default)]
pub struct TypeNames {
    /// Whether only type names fit.
    pub wanted: bool,
    /// How a type name is changed where it is written.
    pub modifiers: Vec<Mod>,
    /// The interface the type is asserted from, if any.
    pub assertable_from: Option<TypeId>,
    /// Whether the type must be comparable.
    pub comparable: bool,
    /// The types the other cases of a type switch name.
    pub seen_cases: Vec<TypeId>,
    /// Where the type name is written.
    pub site: Site,
}

/// Where a type name is written, as far as gopls's `compLitType` and
/// `isTypeParam` tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Site {
    /// Anywhere else.
    #[default]
    Other,
    /// The type of a composite literal.
    CompositeLit,
    /// A type argument.
    TypeArgument,
}

/// What a node on the path tells `expectTypeName` to do next.
#[derive(Clone, Copy, Debug)]
enum Next {
    /// Look at the next node out.
    Go,
    /// Stop looking, keeping what was found.
    Stop,
    /// No type name is expected.
    Nothing,
}

/// What a type name at the place should be: gopls's
/// `expectTypeName`.
pub(super) fn expect_type_name(c: &Completer<'_>) -> TypeNames {
    let mut inf = TypeNames::default();
    for (i, &node) in c.path.iter().enumerate() {
        let next = match node {
            Node::FieldList(_) => {
                inf.wanted = true;
                Next::Stop
            }
            Node::Stmt(stmt) => in_stmt(c, &mut inf, i, stmt),
            Node::Expr(x) => in_expr(c, &mut inf, i, x),
            Node::Spec(spec) => in_spec(c, &mut inf, spec),
            Node::Decl(_)
            | Node::Field(_)
            | Node::Comment(_)
            | Node::CommentGroup(_)
            | Node::File => Next::Go,
        };
        match next {
            Next::Go => {}
            Next::Stop => break,
            Next::Nothing => return TypeNames::default(),
        }
    }
    inf
}

/// What the statement `stmt`, the `i`th of the path, says of a type
/// name: the cases of a type switch want one.
fn in_stmt(c: &Completer<'_>, inf: &mut TypeNames, i: usize, stmt: StmtId) -> Next {
    let Stmt::Case(clause) = stmt.kind() else {
        return if breaks_inference(c, Node::Stmt(stmt), c.pos) {
            Next::Nothing
        } else {
            Next::Go
        };
    };
    let switch = find_switch(c, c.path.get(i + 1..).unwrap_or_default(), clause);
    let Some(Stmt::TypeSwitch(switch)) = switch.map(StmtId::kind) else {
        return Next::Nothing;
    };
    let switch = c.tree().get(switch);
    inf.assertable_from = asserted_from(c, switch.assign);
    inf.wanted = true;
    inf.seen_cases
        .extend(other_cases(c, switch.body).filter_map(|case| type_of(c, case)));
    Next::Stop
}

/// What the expression `x`, the `i`th of the path, says of a type
/// name.
fn in_expr(c: &Completer<'_>, inf: &mut TypeNames, i: usize, x: ExprId) -> Next {
    let tree = c.tree();
    let pos = c.pos;
    match x.kind() {
        Expr::TypeAssert(id) => {
            let assert = tree.get(id);
            if assert.lparen < pos && pos <= assert.rparen {
                inf.assertable_from = type_of(c, assert.x);
                inf.wanted = true;
                return Next::Stop;
            }
            Next::Nothing
        }
        Expr::Star(_) => {
            inf.modifiers.push(Mod::Reference);
            Next::Go
        }
        Expr::CompositeLit(id) => in_composite_type(c, inf, i, id),
        Expr::ArrayType(id) => in_array_type(c, inf, i, id),
        Expr::MapType(id) => {
            inf.wanted = true;
            inf.comparable = holds(c, tree.get(id).key, pos);
            Next::Stop
        }
        Expr::Bad(_)
        | Expr::Ident(_)
        | Expr::Ellipsis(_)
        | Expr::BasicLit(_)
        | Expr::FuncLit(_)
        | Expr::Paren(_)
        | Expr::Selector(_)
        | Expr::Index(_)
        | Expr::IndexList(_)
        | Expr::Slice(_)
        | Expr::Call(_)
        | Expr::Unary(_)
        | Expr::Binary(_)
        | Expr::KeyValue(_)
        | Expr::StructType(_)
        | Expr::FuncType(_)
        | Expr::InterfaceType(_)
        | Expr::ChanType(_) => {
            if breaks_inference(c, Node::Expr(x), pos) {
                Next::Nothing
            } else {
                Next::Go
            }
        }
    }
}

/// What the composite literal `id`, the `i`th of the path, says of a
/// type name in its type.
fn in_composite_type(
    c: &Completer<'_>,
    inf: &mut TypeNames,
    i: usize,
    id: Id<CompositeLit>,
) -> Next {
    let tree = c.tree();
    let pos = c.pos;
    if let Some(ty) = tree.get(id).ty
        && holds(c, ty, pos)
    {
        inf.wanted = true;
        inf.site = Site::CompositeLit;
        if let Some(&Node::Expr(up)) = c.path.get(i + 1)
            && let Expr::Unary(unary) = up.kind()
            && tree.get(unary).op == Token::And
        {
            inf.modifiers.push(Mod::Reference);
        }
    }
    Next::Stop
}

/// What the array or slice type `id`, the `i`th of the path, says of a
/// type name in its element type.
fn in_array_type(c: &Completer<'_>, inf: &mut TypeNames, i: usize, id: Id<ArrayType>) -> Next {
    let array = c.tree().get(id);
    if !holds(c, array.elt, c.pos) {
        return Next::Go;
    }
    inf.wanted = true;
    if let Some(len) = array.len {
        let value = tv(c, len).and_then(|tv| tv.value);
        let int = value.and_then(|v| goconstant::int64_val(v).ok());
        if let Some((len, true)) = int {
            inf.modifiers.push(Mod::ArrayType(len));
        }
    } else {
        inf.modifiers.push(Mod::SliceType);
    }
    if let Some(&Node::Expr(up)) = c.path.get(i + 1)
        && matches!(up.kind(), Expr::ArrayType(_))
    {
        return Next::Go;
    }
    Next::Stop
}

/// What the specification `spec` on the path says of a type name.
fn in_spec(c: &Completer<'_>, inf: &mut TypeNames, spec: SpecId) -> Next {
    let tree = c.tree();
    match spec.kind() {
        Spec::Value(id) => {
            inf.wanted = tree.get(id).ty.is_some_and(|ty| holds(c, ty, c.pos));
            Next::Stop
        }
        Spec::Type(id) => {
            inf.wanted = holds(c, tree.get(id).ty, c.pos);
            Next::Go
        }
        Spec::Import(_) => Next::Go,
    }
}

/// The type of `x` in the first type assertion of the guard of a
/// type switch, as `ast.Inspect` finds it.
fn asserted_from(c: &Completer<'_>, assign: StmtId) -> Option<TypeId> {
    let mut found = None;
    crate::golang::find::inspect(c.tree(), Node::Stmt(assign), |node| {
        if found.is_some() {
            return false;
        }
        if let Node::Expr(x) = node
            && let Expr::TypeAssert(id) = x.kind()
        {
            found = Some(type_of(c, c.tree().get(id).x));
            return false;
        }
        true
    });
    found.flatten()
}
