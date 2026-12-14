//! The hover of a name that means an object, as far as it is built:
//! variables, fields among them, functions, constants, labels, types
//! and the name of a type switch.

use std::sync::Arc;

use gocheck::FileInfo;
use gosyntax::ast::{CommentGroup, Expr, ExprId, Id, Ident, Node, Pos};
use gotypes::path as import_path;
use gotypes::{
    ObjId, ObjKind, Sizes, Spelling, Store, Type, TypeId, object_string_as, type_string,
};

use super::super::objects;
use super::decl::Declared;
use super::package::{self, Listed, Own};
use super::{
    File, Hover, Standing, Told, Types, Unbuilt, builtin, decl, field, renamed, signature, size,
    typename,
};

/// Where an object is declared, as the server knows it.
#[derive(Debug)]
pub struct Declaring {
    /// The file.
    pub file: Arc<File>,
    /// Where its name starts in the file.
    pub pos: Pos,
    /// Whether the file is the hovered one.
    pub here: bool,

    /// Whether the package of the file that the package of the
    /// hovered file depends on is a test variant.
    pub for_test: bool,
    /// The module of the package of the file.
    pub module: Belongs,
}

/// What a package belongs to, as far as a link asks.
#[derive(Debug)]
pub enum Belongs {
    /// No module: the standard library, or a package of GOPATH mode.
    Nothing,
    /// A module without a version.
    Module,
    /// A module with a version: its path and what a link writes in
    /// its place.
    Versioned(String, String),
}

/// What the server knows of the packages around the hovered file.
pub trait Sources: std::fmt::Debug {
    /// Where `obj` is declared, if the server can tell.
    fn declaring(&self, obj: ObjId) -> Option<Declaring>;
    /// Whether the setting `GOPRIVATE` covers the import path `path`.
    fn private(&self, path: &str) -> bool;
    /// The sizes of types for the hovered package.
    fn sizes(&self) -> Sizes;
    /// The file that stands for Go's `builtin.go` or `unsafe.go` and
    /// declares the built-in `obj`.
    ///
    /// # Errors
    ///
    /// What the hover is where there is no such file: gopls's error,
    /// or what is not built.
    fn built_in(&self, obj: ObjId) -> Standing;
    /// The URI of the hovered file.
    fn here(&self) -> &str;
    /// The package of the hovered file.
    fn own(&self) -> Own;
    /// The package the package of the hovered file imports by `path`,
    /// if the server knows of it.
    fn imported(&self, path: &str) -> Option<Listed>;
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
    let pointed = if let Type::Pointer(elem) = store.types.get(gotypes::unalias(store, typ)) {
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
/// innermost selector around it: the last exported defined type on the
/// way from the operand through the embedded fields.
fn enclosing(info: &FileInfo, store: &Store, path: &[Node]) -> Option<ObjId> {
    let selection = field::selector(path).and_then(|id| info.selection(id))?;
    let through = field::implicit(store, selection).into_iter();
    let types = through.filter_map(|field| store.objects.get(field)?.typ);
    std::iter::once(selection.recv)
        .chain(types)
        .filter_map(|typ| exported_named(store, typ))
        .last()
}

/// The name of a link, its path and its anchor.
type Link = (String, String, String);

/// The name of the link, its path and its anchor for the object
/// `obj`, as gopls computes them before it asks whether the path is
/// private.
fn link(store: &Store, obj: ObjId, recv: Option<ObjId>) -> Link {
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
pub(super) fn doc_text(file: &File, group: Option<Id<CommentGroup>>) -> Result<String, Unbuilt> {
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

/// The name of the link of the variable `obj`, its path and its anchor,
/// with the receiver `recv`, as gopls shows them for the declaration
/// `declaring`. `Err` for a name of the standard library, which gopls
/// gives a footer.
fn linked(
    types: Types<'_>,
    obj: ObjId,
    recv: Option<ObjId>,
    declaring: &Declaring,
) -> Result<Link, Unbuilt> {
    let store = types.store;
    let Some(object) = store.objects.get(obj) else {
        return Ok(Default::default());
    };
    let pkg_path = object.pkg.map_or("", |pkg| import_path(store, pkg));
    let exported = store.names.is_exported(object.name);
    // gopls adds the Go version that brought an exported symbol of the
    // standard library, which it knows by the path of its package.
    let dotless = !pkg_path.split('/').next().unwrap_or_default().contains('.');
    let std = matches!(declaring.module, Belongs::Nothing) && dotless;
    let member = object.is_field() || matches!(object.kind, ObjKind::Func { .. });
    if exported && (member || package_level(store, obj)) && std {
        return Err(Unbuilt::Std);
    }
    let (symbol_name, link_path, link_anchor) = link(store, obj, recv);
    let link_path = if declaring.for_test || types.sources.private(&link_path) {
        String::new()
    } else if let Belongs::Versioned(module, resolved) = &declaring.module {
        link_path.replacen(module.as_str(), resolved, 1)
    } else {
        link_path
    };
    Ok((symbol_name, link_path, link_anchor))
}

/// The type name gopls's `typeToObjects` finds for the type of a
/// receiver: the defined type or alias it is, or its element, or none.
fn type_to_object(store: &Store, typ: TypeId) -> Option<ObjId> {
    match store.types.get(typ) {
        Type::Alias(at) => store.types.alias(at).map(|alias| alias.obj),
        Type::Named(at) => store.types.named(at).map(|named| named.obj),
        Type::Pointer(elem) | Type::Slice(elem) => type_to_object(store, elem),
        Type::Array(array) => type_to_object(store, array.elem),
        Type::Chan(chan) => type_to_object(store, chan.elem),
        // No receiver has a basic type, nor any other, in a package
        // without errors: gopls finds none or several there.
        Type::Basic(_)
        | Type::Map(_)
        | Type::Tuple(_)
        | Type::Struct(_)
        | Type::Union(_)
        | Type::TypeParam(_)
        | Type::Signature(_)
        | Type::Interface(_) => None,
    }
}

/// The type that the link of `obj` names it a member of before gopls
/// looks at the selector around it: the declaring type of a field,
/// the type of the receiver of a method.
fn member_of(
    store: &Store,
    obj: ObjId,
    declaring: &Declaring,
    declared: Declared,
) -> Option<ObjId> {
    let object = store.objects.get(obj)?;
    match object.kind {
        ObjKind::Var { .. } if object.is_field() => {
            field::declaring_type(store, obj, &declaring.file, declared)
        }
        ObjKind::Func { .. } => {
            let Type::Signature(at) = store.types.get(object.typ?) else {
                return None;
            };
            let recv = store.types.signature(at).recv?;
            type_to_object(store, store.objects.get(recv)?.typ?)
        }
        ObjKind::Var { .. }
        | ObjKind::PkgName { .. }
        | ObjKind::Const(_)
        | ObjKind::TypeName
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => None,
    }
}

/// The type the link of `obj`, named at the end of `path`, names it a
/// member of: the one it is declared in where that is exported, else
/// the one the selector around it finds.
fn receiver(
    store: &Store,
    info: &FileInfo,
    (obj, path): (ObjId, &[Node]),
    declaring: &Declaring,
    declared: Declared,
) -> Option<ObjId> {
    let exported = |recv: &ObjId| {
        store
            .objects
            .get(*recv)
            .is_some_and(|object| store.names.is_exported(object.name))
    };
    member_of(store, obj, declaring, declared)
        .filter(exported)
        .or_else(|| enclosing(info, store, path))
}

/// What gopls shows in place of the signature of the generic function
/// `obj` at a use of it, the name `path` ends with: the signature of
/// the instance there, and the generic one in a comment after it.
fn inferred(
    store: &Store,
    info: &FileInfo,
    (obj, path): (ObjId, &[Node]),
    spelling: Spelling<'_>,
) -> Option<String> {
    let Some(&Node::Expr(x)) = path.last() else {
        return None;
    };
    let Expr::Ident(id) = x.kind() else {
        return None;
    };
    let instance = info.instance(id)?;
    let Type::Signature(_) = store.types.get(gotypes::unalias(store, instance.typ)) else {
        return None;
    };
    let generic = store.objects.get(obj)?.typ?;
    let shown = object_string_as(store, obj, instance.typ, spelling);
    // gopls keeps a long line short.
    let space = if shown.len() > 60 { '\n' } else { ' ' };
    let written = type_string(store, Some(generic), spelling);
    Some(format!("{shown}{space}// {written}"))
}

/// The hover of the object `obj`, which is no package name and no
/// built-in, named at `path` of `file`.
fn described(
    file: &File,
    info: &FileInfo,
    types: Types<'_>,
    obj: ObjId,
    path: &[Node],
) -> Result<Told, Unbuilt> {
    let store = types.store;
    let tree = file.tree();
    let declaring = types.sources.declaring(obj).ok_or(Unbuilt::Unplaced)?;
    let at_declaration = path
        .last()
        .is_some_and(|&node| tree.pos(node) == declaring.pos);
    let declared = decl::declared(&declaring.file, declaring.pos);
    let documentation = doc_text(&declaring.file, declared.doc)?;
    let renamed = renamed(file);
    let spelling = Spelling::file(types.pkg, &renamed);
    let place = signature::Place {
        file: &declaring.file,
        declared,
        pos: declaring.pos,
    };
    let mut signature = signature::object(store, obj, spelling, place);
    let object = store.objects.get(obj);
    let is_field = object.is_some_and(gotypes::Object::is_field);
    let is_method = object.is_some_and(|object| matches!(object.kind, ObjKind::Func { .. }));
    if is_field || is_method {
        signature.push_str(&field::through(store, info, path, spelling));
    }
    let recv = receiver(store, info, (obj, path), &declaring, declared);
    let single_line = signature.clone();
    if let Some(tag) = field::tag(&declaring.file, declared) {
        signature.push(' ');
        signature.push_str(&tag);
    }
    if let Some(instance) = inferred(store, info, (obj, path), spelling) {
        signature = instance;
    }
    let is_type = object.is_some_and(|object| matches!(object.kind, ObjKind::TypeName));
    let size = if (is_field || is_type) && declaring.here && at_declaration {
        let fields = field::struct_fields(store, info, path);
        size::size_offset(store, types.sources.sizes(), obj, fields)
    } else {
        String::new()
    };
    let shown = typename::shown(types, obj, place, spelling, &size)?.unwrap_or_default();
    if !shown.signature.is_empty() {
        signature = shown.signature;
    } else if !size.is_empty() {
        signature.push_str(" // ");
        signature.push_str(&size);
    }
    let (symbol_name, link_path, link_anchor) = linked(types, obj, recv, &declaring)?;
    Ok(Told {
        single_line,
        signature,
        synopsis: String::from_utf8_lossy(&doccomment::synopsis(documentation.as_bytes()))
            .into_owned(),
        documentation,
        symbol_name,
        link_path,
        link_anchor,
        type_decl: shown.decl,
        methods: shown.methods,
        promoted_fields: shown.promoted,
        footer: String::new(),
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
    let told = match object.kind {
        // A built-in has no place.
        _ if object.pos == Pos::NONE => builtin::told(store, obj, || types.sources.built_in(obj)),
        ObjKind::Builtin(_) | ObjKind::Nil => {
            builtin::told(store, obj, || types.sources.built_in(obj))
        }
        ObjKind::PkgName { .. } => return package::named(types, range, obj),
        ObjKind::Var { .. }
        | ObjKind::Func { .. }
        | ObjKind::Const(_)
        | ObjKind::Label { .. }
        | ObjKind::TypeName => described(file, info, types, obj, path).map_err(Hover::Unbuilt),
    };
    match told {
        Ok(told) => Hover::Told(range, Box::new(told)),
        Err(hover) => hover,
    }
}
