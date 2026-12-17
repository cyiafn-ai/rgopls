//! The edits of extract variable and extract constant, of one
//! expression or of every occurrence of it: gopls's `extractVariable`,
//! `stmtToInsertVarBefore` and `generateName`, and of
//! `collectFreeVars` the objects it lists and the local types it
//! refuses.

use std::collections::HashMap;

use gocheck::Declared;
use gofmt::{Config, print_decl, print_stmt};
use gosyntax::ast::{Decl, Expr, ExprId, Id, Ident, Node, Pos, StmtId, Tree};
use gotypes::{ObjId, ObjKind, ScopeId, Type, innermost, lookup_parent};

use super::super::File;
use super::super::find::{self, inspect};
use super::fixes::{Edit, Fixed};
use super::lines::indent_of;
use super::{Typed, Unbuilt, ancestors, extract, func_decl, insert};

/// What gopls refuses an extraction with, as its message.
type Refused = String;

/// What an extraction comes to: `T`, a refusal of gopls, or a failure
/// that is not ported.
type Outcome<T> = Result<Result<T, Refused>, Unbuilt>;

/// The edits that extract the selection `span` of `file`, or every
/// occurrence of it as `all` says, to a new variable or constant.
///
/// # Errors
///
/// [`Unbuilt`] where gopls would fail in a way not ported here.
pub(super) fn extracted(
    file: &File,
    typed: Typed<'_>,
    span: (Pos, Pos),
    all: bool,
) -> Result<Fixed, Unbuilt> {
    Ok(match edits(file, typed, span, all)? {
        Ok(edits) => Fixed::Edits(edits),
        Err(refused) => Fixed::Failed(refused),
    })
}

/// The expressions that the extraction replaces, whether they are a
/// constant, the innermost scope around each, and how far the file
/// stands into the store's row of positions.
struct Found {
    exprs: Vec<ExprId>,
    constant: bool,
    scopes: Vec<ScopeId>,
    shift: u32,
}

impl Found {
    /// The position `pos` of the file in the store's row.
    const fn lift(&self, pos: Pos) -> Pos {
        pos.plus(self.shift)
    }

    /// The position of the file that `pos` of the store's row is.
    const fn lower(&self, pos: Pos) -> Pos {
        pos.minus(self.shift)
    }
}

/// gopls's `extractVariable`.
fn edits(file: &File, typed: Typed<'_>, span: (Pos, Pos), all: bool) -> Outcome<Vec<Edit>> {
    let found = match found(file, typed, span, all)? {
        Ok(found) => found,
        Err(refused) => return Ok(Err(refused)),
    };
    let first = *found
        .exprs
        .first()
        .ok_or(Unbuilt("extraction of nothing"))?;
    let names = names(typed, &found, first);
    let visible = visible(file, typed, &found, first)?;
    let objects = match objects(file, typed, &found, first) {
        Ok(objects) => objects,
        Err(refused) => return Ok(Err(refused)),
    };
    let path = ancestors(file, visible);
    let tree = file.tree();
    let decl = path.iter().rev().find_map(|&node| func_decl(node));
    let body = match decl.map(|decl| tree.get(decl).body) {
        Some(None) => return Err(Unbuilt("extraction in a function without a body")),
        Some(Some(body)) => Some(body),
        None => None,
    };
    let inside = body.is_some_and(|body| tree.pos(body) <= span.0 && span.0 <= tree.end(body));
    let (at, indent) = if inside {
        let free = |stmt| frees(tree, &objects, (typed, &found), stmt);
        match insert::before(tree, &path, &free) {
            Ok(at) => (at, format!("\n{}", indent_of(file, at))),
            Err(refused) => {
                return Ok(Err(format!(
                    "cannot find location to insert extraction: {refused}"
                )));
            }
        }
    } else {
        let outermost = path.iter().find(|node| {
            matches!(node, Node::Decl(decl) if matches!(decl.kind(), Decl::Func(_) | Decl::Gen(_)))
        });
        let at = outermost.map_or(Pos::NONE, |&node| tree.pos(node));
        (at, "\n".to_owned())
    };
    let short = inside && !found.constant;
    let declared = declaration(file, first, &names, (short, found.constant))?;
    let mut new = declared.replace('\n', &indent);
    new.push_str(&indent);
    let mut edits = vec![Edit {
        start: at,
        end: at,
        new,
    }];
    let joined = names.join(", ");
    edits.extend(found.exprs.iter().map(|&x| Edit {
        start: tree.pos(x),
        end: tree.end(x),
        new: joined.clone(),
    }));
    Ok(Ok(edits))
}

/// The expressions to replace: `canExtractVariable`, and the scope
/// around each.
fn found(file: &File, typed: Typed<'_>, span: (Pos, Pos), all: bool) -> Outcome<Found> {
    let checked =
        extract::extractable(file, span, typed.info).and_then(|(x, ancestors, constant)| {
            let exprs = if all {
                extract::occurrences(file, typed.info, (x, &ancestors))?
            } else {
                extract::on_left(file, x, &ancestors)?;
                vec![x]
            };
            Ok((exprs, constant))
        });
    let (exprs, constant) = match checked {
        Ok(checked) => checked,
        Err(refused) => return Ok(Err(format!("cannot extract: {refused}"))),
    };
    let unplaced = Unbuilt("a file without a place in the store");
    let file_scope = typed.info.scope().ok_or(unplaced)?;
    let start = typed.store.scopes.get(file_scope).ok_or(unplaced)?.pos();
    // The scope of a file starts at its first byte.
    let shift = start.offset();
    let shift = u32::try_from(shift)
        .ok()
        .filter(|_| start.is_valid())
        .ok_or(unplaced)?;
    let tree = file.tree();
    let scopes = exprs
        .iter()
        .map(|&one| innermost(typed.store, file_scope, tree.pos(one).plus(shift)))
        .collect::<Option<Vec<_>>>()
        .ok_or(Unbuilt("an expression outside the scope of its file"))?;
    Ok(Ok(Found {
        exprs,
        constant,
        scopes,
        shift,
    }))
}

/// The names of the new variables or constant: one for each result of
/// a call with more than one, else one.
fn names(typed: Typed<'_>, found: &Found, first: ExprId) -> Vec<String> {
    let store = typed.store;
    let taken = |name: &str| {
        store.names.find(name).is_some_and(|name| {
            let seen = |&scope: &ScopeId| lookup_parent(store, scope, name, Pos::NONE).is_some();
            found.scopes.iter().any(seen)
        })
    };
    let base = if found.constant { "newConst" } else { "newVar" };
    let typ = typed.info.type_of(first).map(|found| found.typ);
    let results = match (first.kind(), typ.map(|typ| store.types.get(typ))) {
        (Expr::Call(_), Some(Type::Tuple(_))) => store.types.vars(typ).len(),
        _ => 1,
    };
    let mut names = Vec::with_capacity(results);
    let mut next = 0;
    for _ in 0..results {
        let (name, after) = fresh(next, base, &taken);
        names.push(name);
        next = after;
    }
    names
}

/// gopls's `generateName`: `base` with the number `next` or the first
/// after it that makes a name not `taken`, and the number after that.
fn fresh<F: Fn(&str) -> bool>(mut next: usize, base: &str, taken: &F) -> (String, usize) {
    let mut name = if next == 0 {
        base.to_owned()
    } else {
        format!("{base}{next}")
    };
    while taken(&name) {
        next += 1;
        name = format!("{base}{next}");
    }
    (name, next + 1)
}

/// The node before which the declaration goes, inside the innermost
/// scope that every expression sees: the first expression, or the
/// node of the scope inside that one around it.
fn visible(file: &File, typed: Typed<'_>, found: &Found, first: ExprId) -> Result<Node, Unbuilt> {
    let scopes = &typed.store.scopes;
    let parent = |scope: ScopeId| scopes.get(scope)?.parent();
    let mut counted: HashMap<ScopeId, usize> = HashMap::new();
    let mut common = None;
    'outer: for &scope in &found.scopes {
        for at in std::iter::successors(Some(scope), |&at| parent(at)) {
            let count = counted.entry(at).or_default();
            *count += 1;
            if *count == found.scopes.len() {
                common = Some(at);
                break 'outer;
            }
        }
    }
    let first_scope = found.scopes.first().copied();
    let common = common.ok_or(Unbuilt("expressions without a common scope"))?;
    if Some(common) == first_scope {
        return Ok(Node::Expr(first));
    }
    let child = std::iter::successors(first_scope, |&at| parent(at))
        .take_while(|&at| at != common)
        .last()
        .ok_or(Unbuilt("a scope outside the common one"))?;
    let scope = scopes.get(child).ok_or(Unbuilt("a scope that is gone"))?;
    let (start, end) = (found.lower(scope.pos()), found.lower(scope.end()));
    let path = find::innermost(file.tree(), file.src().len(), start, end);
    path.last()
        .copied()
        .ok_or(Unbuilt("a scope that holds no node"))
}

/// The objects that the identifiers of `x` name, as `collectFreeVars`
/// lists them, after its test of the local types they have.
fn objects(file: &File, typed: Typed<'_>, found: &Found, x: ExprId) -> Result<Vec<ObjId>, Refused> {
    let tree = file.tree();
    let mut objects = Vec::new();
    inspect(tree, Node::Expr(x), |node| {
        // gopls skips the labels of branch statements: a label is in
        // no statement that `before` asks about, so they count for
        // nothing here.
        let Node::Expr(x) = node else {
            return true;
        };
        let (obj, prune) = if let Expr::Ident(id) = x.kind() {
            (named(typed, id), false)
        } else if matches!(x.kind(), Expr::Selector(_)) {
            (selected(tree, typed, x), true)
        } else {
            return true;
        };
        objects.extend(obj);
        !(prune && obj.is_some())
    });
    let (start, end) = (found.lift(tree.pos(x)), found.lift(tree.end(x)));
    for &obj in &objects {
        if let Some(pos) = local_type(typed, obj)
            && !(start <= pos && pos <= end)
        {
            return Err("Cannot extract selection: the code refers to a local type whose definition lies outside the extracted block".to_owned());
        }
    }
    Ok(objects)
}

/// The object that `id` uses where it is local to a function, or else
/// the one it declares: `collectFreeVars`'s `id`.
fn named(typed: Typed<'_>, id: Id<Ident>) -> Option<ObjId> {
    let Some(used) = typed.info.use_of(id) else {
        return typed.info.def(id).and_then(Declared::object);
    };
    let store = typed.store;
    let object = store.objects.get(used)?;
    if store.names.get(object.name) == "_" || matches!(object.kind, ObjKind::PkgName { .. }) {
        return None;
    }
    // An object of another package is in no position of the file. Of
    // the objects of a file's scope gopls also leaves out, only names
    // of packages are there, and they are out already.
    let parent = object.parent.filter(|_| object.pkg == Some(typed.pkg))?;
    let package = store.packages.get(typed.pkg).map(|package| package.scope);
    (Some(parent) != package).then_some(used)
}

/// The object of the name at the left of the selection `x`, through
/// parentheses and other selections: `collectFreeVars`'s `sel`.
fn selected(tree: &Tree, typed: Typed<'_>, x: ExprId) -> Option<ObjId> {
    let Expr::Selector(selector) = x.kind() else {
        return None;
    };
    let mut left = tree.get(selector).x;
    while let Expr::Paren(paren) = left.kind() {
        left = tree.get(paren).x;
    }
    if let Expr::Ident(id) = left.kind() {
        named(typed, id)
    } else if matches!(left.kind(), Expr::Selector(_)) {
        selected(tree, typed, left)
    } else {
        None
    }
}

/// Where the type name of the defined type or alias that `obj` has is
/// declared, if that type is local to a function: gopls's `isLocal`.
fn local_type(typed: Typed<'_>, obj: ObjId) -> Option<Pos> {
    let store = typed.store;
    let typ = store.objects.get(obj)?.typ?;
    let typ = store.types.get(typ);
    let name = if let Type::Named(at) = typ {
        store.types.named(at)?.obj
    } else if let Type::Alias(at) = typ {
        store.types.alias(at)?.obj
    } else {
        return None;
    };
    let name = store.objects.get(name)?;
    let parent = |scope: ScopeId| store.scopes.get(scope)?.parent();
    let depth = std::iter::successors(name.parent, |&scope| parent(scope)).count();
    (depth >= 4).then_some(name.pos)
}

/// Whether the statement `stmt` declares one of `objects`, which the
/// expression names, so that the declaration cannot go before it.
fn frees(
    tree: &Tree,
    objects: &[ObjId],
    (typed, found): (Typed<'_>, &Found),
    stmt: Option<StmtId>,
) -> bool {
    stmt.is_some_and(|stmt| {
        let declared = |&obj: &ObjId| typed.store.objects.get(obj).map(|object| object.pos);
        let (start, end) = (found.lift(tree.pos(stmt)), found.lift(tree.end(stmt)));
        let inside = |pos: Pos| start <= pos && pos <= end;
        objects.iter().filter_map(declared).any(inside)
    })
}

/// The declaration of `names` as `x`, printed as gopls's `format.Node`
/// prints it: `:=` where `short` is the first of `kinds`, else `const`
/// where the second is, else `var`.
///
/// The declaration is written with the text of `x` and parsed again,
/// which keeps the lines that `x` spans: the printer reads no column.
fn declaration(
    file: &File,
    x: ExprId,
    names: &[String],
    (short, constant): (bool, bool),
) -> Result<String, Unbuilt> {
    let unprinted = Unbuilt("a declaration of the expression that does not print");
    let tree = file.tree();
    let text = file.src().get(tree.pos(x).offset()..tree.end(x).offset());
    let text = String::from_utf8_lossy(text.ok_or(unprinted)?);
    let lhs = names.join(", ");
    let source = if short {
        format!("package p\nfunc _() {{\n{lhs} := {text}\n}}\n")
    } else {
        let keyword = if constant { "const" } else { "var" };
        format!("package p\n{keyword} {lhs} = {text}\n")
    };
    let parsed = File::parse(source.as_bytes());
    if !parsed.errors().is_empty() {
        return Err(unprinted);
    }
    let tree = parsed.tree();
    let &decl = tree.list(tree.file().decls).first().ok_or(unprinted)?;
    let printed = match decl.kind() {
        Decl::Func(func) if short => {
            let body = tree.get(func).body.ok_or(unprinted)?;
            let &stmt = tree.list(tree.get(body).list).first().ok_or(unprinted)?;
            print_stmt(Config::GOFMT, parsed.source(), stmt)
        }
        Decl::Gen(_) if !short => print_decl(Config::GOFMT, parsed.source(), decl),
        Decl::Func(_) | Decl::Gen(_) | Decl::Bad(_) => return Err(unprinted),
    };
    String::from_utf8(printed.map_err(|_unprinted| unprinted)?).map_err(|_not_utf8| unprinted)
}
