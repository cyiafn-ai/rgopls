//! gopls's `refactorRewriteFillSwitch`: x/tools' `fillswitch.Diagnose`,
//! the cases that a switch over a defined type lacks, with a default
//! case that panics, as edits of the file of the request.

use std::collections::HashSet;

use gocheck::Mode;
use gosyntax::ast::{BlockStmt, Expr, ExprId, Id, Node, Stmt, StmtId, Tree};
use gosyntax::literal::quote;
use gotypes::{ObjKind, PkgId, Spelling, Type, TypeId, identical, type_string};

use super::super::File;
use super::super::find::inspect;
use super::super::implementers::{by_name, implementers};
use super::super::objects::type_of;
use super::addimport::add_import;
use super::fixes::Edit;
use super::{Action, Ask, How, Typed, Unbuilt};

/// A switch without a default case.
#[derive(Clone, Copy)]
struct Switch {
    /// The body, whose closing brace the cases go before.
    body: Id<BlockStmt>,
    /// The expression the default case may name again: the tag, the
    /// name of `v := x.(type)` or the `x` of `x.(type)`.
    subject: ExprId,
    /// The type of the value.
    typ: TypeId,
    /// Whether it switches on types.
    on_types: bool,
}

/// "Add cases for T" for each switch statement that the selection
/// touches and that lacks cases, in the order of `ast.Inspect`.
///
/// # Errors
///
/// [`Unbuilt`] for a switch over a generic type.
pub(super) fn switches(ask: &Ask<'_>, typed: Typed<'_>) -> Result<Vec<Action>, Unbuilt> {
    let (start, end) = ask.span;
    let file = ask.file;
    let tree = file.tree();
    let mut stmts = Vec::new();
    inspect(tree, Node::File, |node| {
        if tree.end(node) < start || tree.pos(node) > end {
            return false;
        }
        if let Node::Stmt(stmt) = node {
            stmts.push(stmt);
        }
        true
    });
    let mut actions = Vec::new();
    for switch in stmts
        .into_iter()
        .filter_map(|stmt| switch(tree, typed, stmt))
    {
        let Some((title, edits)) = filled(file, typed, switch)? else {
            continue;
        };
        let ranges = edits.into_iter().map(|edit| {
            let range = file.given_range(edit.start, edit.end)?;
            Some((range, edit.new))
        });
        let ranges = ranges.collect::<Option<Vec<_>>>();
        let ranges = ranges.ok_or(Unbuilt("edits past the end of the text as given"))?;
        actions.push(Action {
            title,
            kind: "refactor.rewrite.fillSwitch",
            how: How::Edit(ranges),
        });
    }
    Ok(actions)
}

/// The switch that `stmt` is, where it has no default case and the
/// value it switches on has a type: gopls's `namedTypeFromTypeSwitch`
/// and `TypeOf(stmt.Tag)`, which [`filled`] asks to be a defined type.
fn switch(tree: &Tree, typed: Typed<'_>, stmt: StmtId) -> Option<Switch> {
    let (body, subject, switched, on_types) = if let Stmt::Switch(switch) = stmt.kind() {
        let switch = tree.get(switch);
        let tag = switch.tag?;
        (switch.body, tag, tag, false)
    } else if let Stmt::TypeSwitch(switch) = stmt.kind() {
        let switch = tree.get(switch);
        let (subject, asserted) = guard(tree, switch.assign)?;
        (switch.body, subject, asserted, true)
    } else {
        return None;
    };
    let default = case_lists(tree, body).any(<[ExprId]>::is_empty);
    let typ = type_of(typed.info, typed.store, switched)?;
    (!default).then_some(Switch {
        body,
        subject,
        typ,
        on_types,
    })
}

/// What the guard `assign` of a type switch names again in the default
/// case, and the `x` of its `x.(type)`.
fn guard(tree: &Tree, assign: StmtId) -> Option<(ExprId, ExprId)> {
    let (name, assert) = if let Stmt::Expr(expr) = assign.kind() {
        (None, tree.get(expr).x)
    } else if let Stmt::Assign(assign) = assign.kind() {
        let assign = tree.get(assign);
        let name = tree.list(assign.lhs).first().copied();
        (name, *tree.list(assign.rhs).first()?)
    } else {
        return None;
    };
    let Expr::TypeAssert(assert) = assert.kind() else {
        return None;
    };
    let asserted = tree.get(assert).x;
    Some((name.unwrap_or(asserted), asserted))
}

/// The lists of expressions of the clauses of `body`, empty for a
/// default clause.
fn case_lists(tree: &Tree, body: Id<BlockStmt>) -> impl Iterator<Item = &[ExprId]> + '_ {
    let clauses = tree.list(tree.get(body).list);
    clauses.iter().filter_map(move |&clause| {
        let Stmt::Case(case) = clause.kind() else {
            return None;
        };
        Some(tree.list(tree.get(case).list))
    })
}

/// The title and the edits of the cases `switch` lacks, if it lacks
/// any: gopls's `suggestedFixSwitch` and `suggestedFixTypeSwitch`.
type Filled = Option<(String, Vec<Edit>)>;

/// See [`Filled`].
///
/// # Errors
///
/// [`Unbuilt`] as [`switches`] says.
fn filled(file: &File, typed: Typed<'_>, switch: Switch) -> Result<Filled, Unbuilt> {
    let store = typed.store;
    let Type::Named(at) = store.types.get(switch.typ) else {
        return Ok(None);
    };
    let named = store
        .types
        .named(at)
        .ok_or(Unbuilt("a defined type the store lost"))?;
    if !named.tparams.is_empty() || named.inst.is_some() {
        return Err(Unbuilt("switches over generic types"));
    }
    let object = store
        .objects
        .get(named.obj)
        .ok_or(Unbuilt("a type name the store lost"))?;
    // A type of the universe has no case: none of its names is
    // exported or declared by the package.
    let Some(declaring) = object.pkg else {
        return Ok(None);
    };
    let renamed = file.renamed();
    let spelling = Spelling::file(typed.pkg, &renamed);
    let mut out = if switch.on_types {
        type_cases(file.tree(), typed, switch, declaring, spelling)
    } else {
        const_cases(file.tree(), typed, switch, declaring, spelling)
    };
    if out.is_empty() {
        return Ok(None);
    }
    let pkg_name = store
        .packages
        .get(declaring)
        .map(|pkg| store.names.get(pkg.name));
    let type_name = format!(
        "{}.{}",
        pkg_name.unwrap_or(""),
        store.names.get(object.name)
    );
    let rbrace = file.tree().get(switch.body).rbrace;
    let mut edits = default_case(
        file,
        typed,
        &mut out,
        &type_name,
        (switch.subject, switch.body),
    )?;
    edits.push(Edit {
        start: rbrace,
        end: rbrace,
        new: out,
    });
    let title = format!(
        "Add cases for {}",
        type_string(store, Some(switch.typ), spelling)
    );
    Ok(Some((title, edits)))
}

/// Appends `case [*][pkg.]name:` to `out`, a tab first after the first.
fn case_line(out: &mut String, pointer: bool, prefix: &str, name: &str) {
    if !out.is_empty() {
        out.push('\t');
    }
    out.push_str("case ");
    if pointer {
        out.push('*');
    }
    if !prefix.is_empty() {
        out.push_str(prefix);
        out.push('.');
    }
    out.push_str(name);
    out.push_str(":\n");
}

/// The cases of the defined types of `declaring` that can be assigned
/// to the type of the value of a type switch, which is an interface
/// unless the file is wrong, and that it has no case of.
fn type_cases(
    tree: &Tree,
    typed: Typed<'_>,
    switch: Switch,
    declaring: PkgId,
    spelling: Spelling<'_>,
) -> String {
    let store = typed.store;
    let existing: HashSet<(TypeId, bool)> = case_lists(tree, switch.body)
        .flatten()
        .copied()
        .filter_map(|x| {
            let found = typed
                .info
                .type_of(x)
                .filter(|found| found.mode == Mode::TypeExpr)?;
            let (typ, pointer) = if let Type::Pointer(elem) = store.types.get(found.typ) {
                (elem, true)
            } else {
                (found.typ, false)
            };
            matches!(store.types.get(typ), Type::Named(_)).then_some((typ, pointer))
        })
        .collect();
    let prefix = spelling.prefix(store, declaring);
    let mut out = String::new();
    for implementer in implementers(store, typed.pkg, declaring, switch.typ) {
        let (typ, pointer) = implementer.parts();
        if existing.contains(&(typ, pointer)) {
            continue;
        }
        let Some(Type::Named(at)) = Some(store.types.get(typ)) else {
            continue;
        };
        let name = store
            .types
            .named(at)
            .and_then(|named| store.objects.get(named.obj));
        let name = name.map_or("", |object| store.names.get(object.name));
        case_line(&mut out, pointer, &prefix, name);
    }
    out
}

/// The cases of the constants of `declaring` of the type of an
/// expression switch that it has no case of.
fn const_cases(
    tree: &Tree,
    typed: Typed<'_>,
    switch: Switch,
    declaring: PkgId,
    spelling: Spelling<'_>,
) -> String {
    let store = typed.store;
    // Go keeps the constants among the uses with a value; only
    // constants are looked up in the set, and a constant's use always
    // has a value, so the set keeps every use.
    let existing: HashSet<_> = case_lists(tree, switch.body)
        .flatten()
        .copied()
        .filter_map(|x| {
            let name = if let Expr::Selector(sel) = x.kind() {
                tree.get(sel).sel
            } else if let Expr::Ident(id) = x.kind() {
                id
            } else {
                return None;
            };
            typed.info.use_of(name)
        })
        .collect();
    let prefix = spelling.prefix(store, declaring);
    let mut out = String::new();
    for obj in by_name(store, declaring) {
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let reachable = object.pkg == Some(typed.pkg) || store.names.is_exported(object.name);
        let same = object
            .typ
            .is_some_and(|typ| identical(store, typ, switch.typ));
        if matches!(object.kind, ObjKind::Const(_)) && reachable && same && !existing.contains(&obj)
        {
            case_line(&mut out, false, &prefix, store.names.get(object.name));
        }
    }
    out
}

/// Appends the default case to `out`, which panics with the value of
/// `subject` where it is a dotted path, and gives the edits that import
/// `fmt` for it at the closing brace of `body`: gopls's
/// `addDefaultCase`.
///
/// # Errors
///
/// [`Unbuilt`] where the closing brace is in no scope of the file.
fn default_case(
    file: &File,
    typed: Typed<'_>,
    out: &mut String,
    type_name: &str,
    (subject, body): (ExprId, Id<BlockStmt>),
) -> Result<Vec<Edit>, Unbuilt> {
    out.push_str("\tdefault:\n");
    let mut path = String::new();
    if !dotted(file, subject, &mut path) {
        let message = quote(&format!("unexpected {type_name}"));
        out.push_str("\t\tpanic(");
        out.push_str(&message);
        out.push_str(")\n\t");
        return Ok(Vec::new());
    }
    let rbrace = file.tree().get(body).rbrace;
    let (prefix, edits) = add_import(file, typed, ("fmt", "fmt", "Sprintf"), rbrace)
        .ok_or(Unbuilt("a switch in no scope of the file"))?;
    let format = format!("unexpected {type_name}: %#v");
    for part in [
        "\t\tpanic(",
        &prefix,
        "Sprintf(",
        &quote(&format),
        ", ",
        &path,
        "))\n\t",
    ] {
        out.push_str(part);
    }
    Ok(edits)
}

/// Writes `x` to `out` where it is a dotted path of names, `a.b.c`.
fn dotted(file: &File, x: ExprId, out: &mut String) -> bool {
    let tree = file.tree();
    if let Expr::Ident(id) = x.kind() {
        out.push_str(&String::from_utf8_lossy(tree.get(id).name(file.src())));
        return true;
    }
    let Expr::Selector(sel) = x.kind() else {
        return false;
    };
    let sel = tree.get(sel);
    if !dotted(file, sel.x, out) {
        return false;
    }
    out.push('.');
    out.push_str(&String::from_utf8_lossy(tree.get(sel.sel).name(file.src())));
    true
}
