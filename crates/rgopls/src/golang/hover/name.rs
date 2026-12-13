//! The hover of a name that means an object, as far as it is built:
//! variables but fields, and the name of a type switch.

use std::sync::Arc;

use gocheck::FileInfo;
use gosyntax::ast::{CommentGroup, Expr, ExprId, Id, Ident, Node, Pos};
use gotypes::path as import_path;
use gotypes::{ObjId, ObjKind, Spelling, Store, TypeId, object_string, object_string_as};

use super::super::objects;
use super::{File, Hover, Told, Types, Unbuilt, decl, renamed};

/// Where an object is declared, as the server knows it.
#[derive(Debug)]
pub struct Declaring {
    /// The file.
    pub file: Arc<File>,
    /// Where its name starts in the file.
    pub pos: Pos,
    /// Whether the package of the file that the package of the
    /// hovered file depends on is a test variant.
    pub for_test: bool,
    /// The path of its module and what a link writes in its place,
    /// for a module with a version.
    pub module: Option<(String, String)>,
}

/// What the server knows of the packages around the hovered file.
pub trait Sources: std::fmt::Debug {
    /// Where `obj` is declared, if the server can tell.
    fn declaring(&self, obj: ObjId) -> Option<Declaring>;
    /// Whether the setting `GOPRIVATE` covers the import path `path`.
    fn private(&self, path: &str) -> bool;
}

/// Whether `obj` is declared in the scope of its package: x/tools'
/// `IsPackageLevel`.
fn package_level(store: &Store, obj: ObjId) -> bool {
    let Some(object) = store.objects.get(obj) else {
        return false;
    };
    let scope = object
        .pkg
        .and_then(|pkg| store.packages.get(pkg))
        .map(|pkg| pkg.scope);
    scope.is_some() && object.parent == scope
}

/// The exported defined type that `typ` is, or points to: a defined
/// pointer type is itself, as with x/tools' `Unpointer`.
fn exported_named(store: &Store, typ: TypeId) -> Option<ObjId> {
    let pointed =
        if let gotypes::Type::Pointer(elem) = store.types.get(gotypes::unalias(store, typ)) {
            elem
        } else {
            typ
        };
    let named = gotypes::as_named(store, pointed)?;
    let obj = store.types.named(named)?.obj;
    let name = store.objects.get(obj)?.name;
    store.names.is_exported(name).then_some(obj)
}

/// The receiver gopls's `searchForEnclosing` finds for a name in the
/// innermost selector around it. `Err` where the selection goes through
/// embedded fields, which is not built.
fn enclosing(info: &FileInfo, store: &Store, path: &[Node]) -> Result<Option<ObjId>, Unbuilt> {
    let selector = path.iter().rev().find_map(|&node| {
        if let Node::Expr(x) = node
            && let Expr::Selector(id) = x.kind()
        {
            Some(id)
        } else {
            None
        }
    });
    let Some(selection) = selector.and_then(|id| info.selection(id)) else {
        return Ok(None);
    };
    if selection.index.as_slice().len() > 1 {
        return Err(Unbuilt::Embedded);
    }
    Ok(exported_named(store, selection.recv))
}

/// The name of the link, its path and its anchor for the object
/// `obj` of the package `pkg`, as gopls computes them before it asks
/// whether the path is private.
fn link(store: &Store, obj: ObjId, recv: Option<ObjId>) -> (String, String, String) {
    let Some(object) = store.objects.get(obj) else {
        return Default::default();
    };
    let pkg = object
        .pkg
        .and_then(|pkg| store.packages.get(pkg).map(|package| (pkg, package)));
    let Some((pkg, package)) = pkg else {
        return Default::default();
    };
    let (pkg_name, name) = (store.names.get(package.name), store.names.get(object.name));
    let exported = store.names.is_exported(object.name);
    let recv = recv.and_then(|recv| store.objects.get(recv).map(|object| (recv, object)));
    let (symbol, linked, anchor) = if let Some((recv, recv_object)) = recv {
        let recv_name = store.names.get(recv_object.name);
        // `enclosing` finds only exported types.
        let linked = exported && package_level(store, recv);
        (
            format!("({pkg_name}.{recv_name}).{name}"),
            linked,
            format!("{recv_name}.{name}"),
        )
    } else {
        (
            format!("{pkg_name}.{name}"),
            exported && package_level(store, obj),
            name.to_owned(),
        )
    };
    if linked {
        (symbol, import_path(store, pkg).to_owned(), anchor)
    } else {
        (symbol, String::new(), String::new())
    }
}

/// The text of the doc comment `group` of `file`, or `Err` where a
/// comment of it may hold a doc link, which gopls resolves.
fn doc_text(file: &File, group: Option<Id<CommentGroup>>) -> Result<String, Unbuilt> {
    let Some(group) = group else {
        return Ok(String::new());
    };
    let (tree, src) = (file.tree(), file.src());
    let group = tree.get(group);
    if tree
        .list(group.list)
        .iter()
        .any(|comment| comment.text(src).contains(&b'['))
    {
        return Err(Unbuilt::DocLinks);
    }
    Ok(String::from_utf8_lossy(&group.text(tree, src)).into_owned())
}

/// The hover of the variable `obj`, which is no field, named at
/// `path` of `file`.
fn variable(
    file: &File,
    info: &FileInfo,
    types: Types<'_>,
    obj: ObjId,
    path: &[Node],
) -> Result<Told, Unbuilt> {
    let store = types.store;
    let declaring = types.sources.declaring(obj).ok_or(Unbuilt::Unplaced)?;
    let documentation = doc_text(
        &declaring.file,
        decl::doc_comment(&declaring.file, declaring.pos),
    )?;
    let renamed = renamed(file);
    let signature = object_string(store, obj, Spelling::file(types.pkg, &renamed));
    let recv = enclosing(info, store, path)?;
    let (symbol_name, link_path, link_anchor) = link(store, obj, recv);
    let pkg_path = store
        .objects
        .get(obj)
        .and_then(|object| object.pkg)
        .map_or("", |pkg| import_path(store, pkg));
    let exported = store
        .objects
        .get(obj)
        .is_some_and(|object| store.names.is_exported(object.name));
    // gopls adds the Go version that brought an exported symbol of the
    // standard library.
    let std = !pkg_path.split('/').next().unwrap_or_default().contains('.');
    if exported && package_level(store, obj) && std {
        return Err(Unbuilt::Std);
    }
    let link_path = if declaring.for_test || types.sources.private(&link_path) {
        String::new()
    } else if let Some((module, resolved)) = &declaring.module {
        link_path.replacen(module.as_str(), resolved, 1)
    } else {
        link_path
    };
    Ok(Told {
        single_line: signature.clone(),
        signature,
        synopsis: String::from_utf8_lossy(&doccomment::synopsis(documentation.as_bytes()))
            .into_owned(),
        documentation,
        symbol_name,
        link_path,
        link_anchor,
    })
}

/// The hover of the name `id`, the innermost node `path` ends with,
/// which means the objects `objects`.
pub fn named(
    file: &File,
    info: &FileInfo,
    types: Types<'_>,
    (id, objects): (Id<Ident>, &[ObjId]),
    path: &[Node],
) -> Hover {
    let tree = file.tree();
    let node = Node::Expr(ExprId::from(id));
    let Some(range) = file.range(tree.pos(node), tree.end(node)) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let Some(&obj) = objects.first() else {
        return Hover::Nothing;
    };
    let store = types.store;
    if let Some(typ) = objects::switch_type((tree, store), info, path, id) {
        let renamed = renamed(file);
        let signature = object_string_as(store, obj, typ, Spelling::file(types.pkg, &renamed));
        let symbol_name = store
            .objects
            .get(obj)
            .map_or("", |object| store.names.get(object.name));
        let told = Told {
            single_line: signature.clone(),
            signature,
            symbol_name: symbol_name.to_owned(),
            ..Told::default()
        };
        return Hover::Told(range, Box::new(told));
    }
    let Some(object) = store.objects.get(obj) else {
        return Hover::Nothing;
    };
    let told = if !matches!(object.kind, ObjKind::Var { .. }) {
        Err(Unbuilt::Object)
    } else if object.is_field() {
        Err(Unbuilt::Field)
    } else {
        variable(file, info, types, obj, path)
    };
    match told {
        Ok(told) => Hover::Told(range, Box::new(told)),
        Err(unbuilt) => Hover::Unbuilt(unbuilt),
    }
}
