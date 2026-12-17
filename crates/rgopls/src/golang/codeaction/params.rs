//! When the producers that change a signature apply: gopls's
//! `findParam`, `removableParameter` and the moves of a parameter.

use gocheck::Declared;
use gosyntax::ast::{Expr, Field, FieldList, FuncDecl, Id, Ident, Node, Tree};

use super::super::enclosing;
use super::super::find::inspect;
use super::{Action, Argument, Ask, Command, How, Typed, func_decl};

/// The parameter a selection is in: gopls's `paramInfo`.
struct Param {
    /// The declaration of the function.
    decl: FuncDecl,
    /// The field of the parameter, if the selection is in one of the
    /// parameters, with the index of the parameter.
    field: Option<(Field, usize)>,
    /// The name the selection is in, or the one name of the field.
    name: Option<Id<Ident>>,
}

/// How many parameters or results `list` declares: Go's `NumFields`.
fn count(tree: &Tree, list: Option<Id<FieldList>>) -> usize {
    let Some(list) = list else {
        return 0;
    };
    let fields = tree.list(tree.get(list).list);
    fields.iter().map(|field| field.names.len().max(1)).sum()
}

/// The parameter a selection is in: gopls's `findParam`, which takes
/// the outermost identifier, field and function declaration around it.
fn find(ask: &Ask<'_>) -> Option<Param> {
    let (file, (start, end)) = (ask.file, ask.span);
    let tree = file.tree();
    let path = enclosing::path(tree, file.src(), start, end).nodes;
    let (mut id, mut field, mut decl) = (None, None, None);
    for &node in &path {
        if let Node::Expr(x) = node
            && let Expr::Ident(ident) = x.kind()
        {
            id = Some(ident);
        }
        if let Node::Field(at) = node {
            field = Some(at);
        }
        decl = func_decl(node).or(decl);
    }
    let decl = tree.get(decl?);
    let mut param = Param {
        decl,
        field: None,
        name: None,
    };
    let Some(field) = field else {
        return Some(param);
    };
    let params = tree.get(tree.get(decl.ty).params).list;
    let mut index = 0;
    for at in (0..params.len()).map(|at| params.id(at)) {
        let one = tree.get(at);
        if at != field {
            index += one.names.len().max(1);
            continue;
        }
        param.field = Some((one, index));
        let names = tree.list(one.names);
        if let Some(found) = names.iter().position(|&name| Some(name) == id) {
            param.field = Some((one, index + found));
            param.name = id;
        } else if let &[name] = names {
            param.name = Some(name);
        }
        break;
    }
    Some(param)
}

/// Whether the parameter can go: it has no name, or `_`, or its body
/// does not use it, in a package without errors.
fn removable(ask: &Ask<'_>, typed: Typed<'_>, param: &Param) -> bool {
    let tree = ask.file.tree();
    let (Some((field, _)), Some(body)) = (param.field, param.decl.body) else {
        return false;
    };
    if typed.flawed {
        return false;
    }
    if field.names.is_empty() {
        return true;
    }
    let Some(name) = param.name else {
        return false;
    };
    if tree.get(name).name(ask.file.src()) == b"_" {
        return true;
    }
    let Some(object) = typed.info.def(name).and_then(Declared::object) else {
        return false;
    };
    let mut used = false;
    inspect(tree, Node::Stmt(body.into()), |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
            && typed.info.use_of(id) == Some(object)
        {
            used = true;
        }
        !used
    });
    !used
}

/// An action that runs `gopls.change_signature` with the parameters
/// in the order `params` gives.
fn change(kind: &'static str, title: &str, params: Vec<usize>, results: usize) -> Action {
    let command = Command {
        title: title.to_owned(),
        name: "gopls.change_signature",
        arguments: vec![Argument::Signature { params, results }],
    };
    Action {
        title: title.to_owned(),
        kind,
        how: How::Resolvable(command),
    }
}

/// Whether the field's type is `...T`.
const fn variadic(field: &Field) -> bool {
    matches!(field.ty.kind(), Expr::Ellipsis(_))
}

/// "Remove unused parameter", "Move parameter left" or "Move parameter
/// right", as `kind` asks, for a selection in a parameter of a function
/// declaration that can change so.
pub(super) fn params(ask: &Ask<'_>, typed: Typed<'_>, kind: &'static str) -> Vec<Action> {
    let tree = ask.file.tree();
    let Some(param) = find(ask) else {
        return Vec::new();
    };
    let Some((field, index)) = param.field else {
        return Vec::new();
    };
    let ty = tree.get(param.decl.ty);
    let total = count(tree, Some(ty.params));
    let results = count(tree, ty.results);
    let mut order: Vec<usize> = (0..total).collect();
    match kind {
        "refactor.rewrite.removeUnusedParam" => {
            if !removable(ask, typed, &param) {
                return Vec::new();
            }
            order.retain(|&at| at != index);
            vec![change(kind, "Remove unused parameter", order, results)]
        }
        "refactor.rewrite.moveParamLeft" => {
            if index == 0 || variadic(&field) {
                return Vec::new();
            }
            order.swap(index, index - 1);
            vec![change(kind, "Move parameter left", order, results)]
        }
        _ => {
            let fields = tree.list(tree.get(ty.params).list);
            let last_variadic = fields.last().is_some_and(variadic);
            if index + 1 >= total || (index + 2 == total && last_variadic) {
                return Vec::new();
            }
            order.swap(index, index + 1);
            vec![change(kind, "Move parameter right", order, results)]
        }
    }
}
