//! The producers of source actions that only read: gopls's `addTest`,
//! `goAssembly`, `goDoc` with `DocFragment`, `goFreeSymbols`,
//! `goSplitPackage`, `goTest`, `toggleCompilerOptDetails` and
//! `goplsDocFeatures`.

use gosyntax::ast::{Decl, Expr, Node, Spec, Tree};
use gotypes::{NamedRef, ObjId, ObjKind, PkgId, Store, Type};

use super::super::enclosing;
use super::super::objects::{kind, object_of, package_level, recv_base};
use super::{Action, Argument, Ask, Command, How, Typed, Unbuilt};

/// A source action of `kind` that runs `command`.
fn run(kind: &'static str, command: Command) -> Action {
    Action {
        title: command.title.clone(),
        kind,
        how: How::Command(command),
    }
}

/// The name of an identifier of the file.
fn name_of(ask: &Ask<'_>, id: gosyntax::ast::Id<gosyntax::ast::Ident>) -> String {
    let tree = ask.file.tree();
    String::from_utf8_lossy(tree.get(id).name(ask.file.src())).into_owned()
}

/// "Add test for F", for a selection in a declared function `F` of a
/// package that is not built for a test.
pub(super) fn add_test(ask: &Ask<'_>, typed: Typed<'_>) -> Vec<Action> {
    if !typed.package.for_test.as_str().is_empty() {
        return Vec::new();
    }
    let (start, end) = ask.span;
    let path = enclosing::path(ask.file.tree(), ask.file.src(), start, end).nodes;
    let Some(&Node::Decl(decl)) = path.len().checked_sub(2).and_then(|at| path.get(at)) else {
        return Vec::new();
    };
    let Decl::Func(decl) = decl.kind() else {
        return Vec::new();
    };
    let tree = ask.file.tree();
    let decl = tree.get(decl);
    let name = name_of(ask, decl.name);
    if name == "_" || name == "init" || tree.get(decl.ty).type_params.is_some() {
        return Vec::new();
    }
    let command = Command {
        title: format!("Add test for {name}"),
        name: "gopls.add_test",
        arguments: vec![Argument::Location],
    };
    vec![run("source.addTest", command)]
}

/// The type of the function `func` has no type parameters, of its own
/// or of its receiver.
fn not_generic(store: &Store, func: ObjId) -> bool {
    let typ = store.objects.get(func).and_then(|object| object.typ);
    let Some(Type::Signature(sig)) = typ.map(|typ| store.types.get(typ)) else {
        return false;
    };
    let sig = store.types.signature(sig);
    sig.tparams.is_empty() && sig.rparams.is_empty()
}

/// The name of the declaration `node` for the title of an assembly
/// action, with the end of its linker symbol, if it has one.
fn compiled(ask: &Ask<'_>, typed: Typed<'_>, node: Node) -> Option<(String, String)> {
    let tree = ask.file.tree();
    let store = typed.store;
    match node {
        Node::Decl(decl) => {
            let Decl::Func(decl) = decl.kind() else {
                return None;
            };
            let name = tree.get(decl).name;
            let func = typed.info.def(name).and_then(gocheck::Declared::object)?;
            let object = store.objects.get(func)?;
            let named = store.names.get(object.name);
            if !matches!(object.kind, ObjKind::Func { .. })
                || named == "_"
                || !not_generic(store, func)
            {
                return None;
            }
            let mut symbol = String::new();
            if let Some((pointer, base)) = recv_base(store, func) {
                let base = store
                    .types
                    .named_at(base)
                    .and_then(|named| store.objects.get(named.obj));
                let base = base.map_or("", |base| store.names.get(base.name));
                if pointer {
                    symbol.push_str("(*");
                    symbol.push_str(base);
                    symbol.push(')');
                } else {
                    symbol.push_str(base);
                }
                symbol.push('.');
            }
            symbol.push_str(named);
            Some((name_of(ask, name), symbol))
        }
        Node::Spec(spec) => {
            let Spec::Value(spec) = spec.kind() else {
                return None;
            };
            let spec = tree.get(spec);
            let first = *tree.list(spec.names).first()?;
            if tree.list(spec.values).is_empty() {
                return None;
            }
            let var = typed.info.def(first).and_then(gocheck::Declared::object)?;
            let object = store.objects.get(var)?;
            package_level(store, object)
                .then(|| ("package initializer".to_owned(), "init".to_owned()))
        }
        Node::Expr(_)
        | Node::Stmt(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::File => None,
    }
}

/// "Browse ARCH assembly for F", for a selection in a function or a
/// variable of the package scope with a value that the compiler
/// builds.
pub(super) fn assembly(ask: &Ask<'_>, typed: Typed<'_>) -> Vec<Action> {
    let store = typed.store;
    let Some(pkg) = store.packages.get(typed.pkg) else {
        return Vec::new();
    };
    let prefix = if store.names.get(pkg.name) == "main" {
        "main"
    } else {
        store.names.get(pkg.path)
    };
    let path = ask.path();
    let found = path
        .iter()
        .rev()
        .find_map(|&node| compiled(ask, typed, node));
    let Some((name, symbol)) = found else {
        return Vec::new();
    };
    let command = Command {
        title: format!("Browse {} assembly for {name}", ask.session.goarch),
        name: "gopls.assembly",
        arguments: vec![
            Argument::Text(ask.session.view.to_owned()),
            Argument::Text(typed.package.id.as_str().to_owned()),
            Argument::Text(format!("{prefix}.{symbol}")),
        ],
    };
    vec![run("source.assembly", command)]
}

/// What a selection names for its documentation: gopls's `thing`.
enum Thing {
    /// A symbol it refers to.
    Symbol(ObjId),
    /// A package it refers to.
    Package(PkgId),
    /// The declaration of the package scope it is in.
    Enclosing(ObjId),
    /// Nothing.
    Nothing,
}

/// What the selection names: gopls's `thingAtPoint`.
fn thing_at(ask: &Ask<'_>, typed: Typed<'_>) -> Thing {
    let tree = ask.file.tree();
    let info = typed.info;
    let imported = |obj: ObjId| {
        let Some(ObjKind::PkgName { imported }) =
            typed.store.objects.get(obj).map(|object| object.kind)
        else {
            return None;
        };
        Some(imported)
    };
    let path = ask.path();
    let spec = path.iter().rev().find_map(|&node| {
        let Node::Spec(spec) = node else {
            return None;
        };
        let Spec::Import(spec) = spec.kind() else {
            return None;
        };
        Some(spec)
    });
    if let Some(pkg) = spec.and_then(|spec| info.import(spec)).and_then(imported) {
        return Thing::Package(pkg);
    }
    let object = path.last().and_then(|&node| named_by(tree, info, node));
    if let Some(object) = object {
        return imported(object).map_or(Thing::Symbol(object), Thing::Package);
    }
    let outermost = path.iter().find_map(|&node| declared_name(tree, node));
    let declared = outermost
        .and_then(|id| info.def(id))
        .and_then(gocheck::Declared::object);
    declared.map_or(Thing::Nothing, Thing::Enclosing)
}

/// The object the name or selector `node` names.
fn named_by(tree: &Tree, info: &gocheck::FileInfo, node: Node) -> Option<ObjId> {
    let Node::Expr(x) = node else {
        return None;
    };
    if let Expr::Selector(selector) = x.kind() {
        return info.use_of(tree.get(selector).sel);
    }
    let Expr::Ident(id) = x.kind() else {
        return None;
    };
    object_of(info, id)
}

/// The name that `node` declares, if it is a function, a value spec
/// or a type spec: the first name of a value spec.
fn declared_name(tree: &Tree, node: Node) -> Option<gosyntax::ast::Id<gosyntax::ast::Ident>> {
    match node {
        Node::Decl(decl) => match decl.kind() {
            Decl::Func(decl) => Some(tree.get(decl).name),
            Decl::Gen(_) | Decl::Bad(_) => None,
        },
        Node::Spec(spec) => match spec.kind() {
            Spec::Value(spec) => tree.list(tree.get(spec).names).first().copied(),
            Spec::Type(spec) => Some(tree.get(spec).name),
            Spec::Import(_) => None,
        },
        Node::Expr(_)
        | Node::Stmt(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::File => None,
    }
}

/// The title of the documentation of a selection: gopls's
/// `DocFragment`, or nothing for a built-in.
fn doc_title(ask: &Ask<'_>, typed: Typed<'_>) -> Option<String> {
    let store = typed.store;
    let names = &store.names;
    let whole = |pkg: PkgId| {
        let pkg = store.packages.get(pkg)?;
        let path = names.get(pkg.path);
        let name = path.strip_suffix("_test").map_or_else(
            || names.get(pkg.name).to_owned(),
            |tested| tested.rsplit('/').next().unwrap_or(tested).to_owned(),
        );
        Some(format!("Browse documentation for package {name}"))
    };
    let symbol = match thing_at(ask, typed) {
        Thing::Package(pkg) => return whole(pkg),
        Thing::Nothing => return whole(typed.pkg),
        Thing::Symbol(obj) | Thing::Enclosing(obj) => obj,
    };
    let pkg = store.objects.get(symbol)?.pkg?;
    let Some((symbol, method)) = exported(store, symbol) else {
        return whole(pkg);
    };
    if names.get(store.packages.get(pkg)?.path).ends_with("_test") {
        return whole(typed.pkg);
    }
    let object = store.objects.get(symbol)?;
    let qualifier = if pkg == typed.pkg {
        String::new()
    } else {
        format!("{}.", names.get(store.packages.get(pkg)?.name))
    };
    let name = names.get(object.name);
    if package_level(store, object) {
        return Some(format!(
            "Browse documentation for {} {qualifier}{name}",
            kind(store, object)
        ));
    }
    let Some((pointer, base)) = method.filter(|_| matches!(object.kind, ObjKind::Func { .. }))
    else {
        return whole(typed.pkg);
    };
    let base = store
        .types
        .named_at(base)
        .and_then(|named| store.objects.get(named.obj))?;
    if !names.is_exported(base.name) {
        return whole(pkg);
    }
    let star = if pointer { "*" } else { "" };
    let base = names.get(base.name);
    Some(format!(
        "Browse documentation for method {qualifier}({star}{base}).{name}"
    ))
}

/// Whether the receiver of a method is a pointer, and the type it
/// names.
type Receiver = (bool, NamedRef);

/// A symbol to browse the documentation of, with its receiver if it is
/// a method.
type Browsed = (ObjId, Option<Receiver>);

/// The symbol whose documentation an editor browses for `symbol`, with
/// the receiver of a method: the symbol if it is exported, else the
/// exported type that receives the method it is, else nothing.
fn exported(store: &Store, symbol: ObjId) -> Option<Browsed> {
    let names = &store.names;
    if names.is_exported(store.objects.get(symbol)?.name) {
        return Some((symbol, recv_base(store, symbol)));
    }
    let base = recv_base(store, symbol)
        .and_then(|(_, at)| store.types.named_at(at))?
        .obj;
    let visible = store
        .objects
        .get(base)
        .is_some_and(|base| names.is_exported(base.name));
    visible.then_some((base, None))
}

/// "Browse documentation for X".
pub(super) fn doc(ask: &Ask<'_>, typed: Typed<'_>) -> Vec<Action> {
    let Some(title) = doc_title(ask, typed) else {
        return Vec::new();
    };
    let command = Command {
        title,
        name: "gopls.doc",
        arguments: vec![Argument::Doc],
    };
    vec![run("source.doc", command)]
}

/// "Browse free symbols", for a selection that is not empty.
pub(super) fn free_symbols(ask: &Ask<'_>) -> Vec<Action> {
    if ask.range.start == ask.range.end {
        return Vec::new();
    }
    let command = Command {
        title: "Browse free symbols".to_owned(),
        name: "gopls.free_symbols",
        arguments: vec![
            Argument::Text(ask.session.view.to_owned()),
            Argument::Location,
        ],
    };
    vec![run("source.freesymbols", command)]
}

/// "Split package P".
pub(super) fn split_package(ask: &Ask<'_>, typed: Typed<'_>) -> Vec<Action> {
    let package = typed.package;
    let mut title = String::from("Split package ");
    title.push_str(&gosyntax::literal::quote(&package.name));
    let command = Command {
        title,
        name: "gopls.split_package",
        arguments: vec![
            Argument::Text(ask.session.view.to_owned()),
            Argument::Text(package.id.as_str().to_owned()),
        ],
    };
    vec![run("source.splitPackage", command)]
}

/// "Run tests and benchmarks": nothing for a file that is not a test.
///
/// # Errors
///
/// [`Unbuilt`] for a test file.
pub(super) fn test(ask: &Ask<'_>) -> Result<Vec<Action>, Unbuilt> {
    if ask.session.uri.ends_with("_test.go") {
        return Err(Unbuilt("tests in a test file"));
    }
    Ok(Vec::new())
}

/// "Show compiler optimization details for DIR", where the file has a
/// package. rgopls runs no command that shows them, so it never hides
/// them.
pub(super) fn toggle_details(ask: &Ask<'_>) -> Vec<Action> {
    let Some(dir) = ask.session.package_dir else {
        return Vec::new();
    };
    let base = dir.trim_end_matches('/').rsplit('/').next().unwrap_or(dir);
    let mut title = String::from("Show compiler optimization details for ");
    title.push_str(&gosyntax::literal::quote(base));
    let command = Command {
        title,
        name: "gopls.gc_details",
        arguments: vec![Argument::Text(ask.session.uri.to_owned())],
    };
    vec![run("source.toggleCompilerOptDetails", command)]
}

/// "Browse gopls feature documentation", always.
pub(super) fn features() -> Action {
    let command = Command {
        title: "Browse gopls feature documentation".to_owned(),
        name: "gopls.client_open_url",
        arguments: vec![Argument::Text("https://go.dev/gopls/features".to_owned())],
    };
    run("gopls.doc.features", command)
}
