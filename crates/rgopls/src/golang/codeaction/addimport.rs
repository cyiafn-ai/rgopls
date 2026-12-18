//! x/tools' `refactor.AddImport`: the name that a file reaches a member
//! of a package by at a place, and the edits that import the package
//! where the file does not.

use gosyntax::ast::{Decl, DeclId, ImportSpec, Node, Pos, Spec, Tree};
use gosyntax::literal::quote;
use gosyntax::token::Token;
use gotypes::{ObjKind, innermost, lookup_parent, path};

use super::super::File;
use super::Typed;
use super::fixes::Edit;

/// What is written before a member of a package, and the edits that
/// import the package for it.
pub(super) type Prefixed = (String, Vec<Edit>);

/// The specs of an import declaration, each where it starts with the
/// text of its path, and where its parenthesis closes.
type Group = (Vec<(Pos, Vec<u8>)>, Pos);

/// What is written before `member` of the package `pkgpath` at `pos`
/// of `file`, and the edits that import the package under a name
/// derived from `preferred` where no import of it reaches `pos`.
///
/// None where `pos` is in no scope of the file, where x/tools panics.
pub(super) fn add_import(
    file: &File,
    typed: Typed<'_>,
    (preferred, pkgpath, member): (&str, &str, &str),
    pos: Pos,
) -> Option<Prefixed> {
    let store = typed.store;
    let (file_scope, shift) = typed.placed().ok()?;
    let at = pos.plus(shift);
    let scope = innermost(store, file_scope, at)?;
    let lookup = |name: &str| {
        let name = store.names.find(name)?;
        lookup_parent(store, scope, name, at)
    };
    let tree = file.tree();
    for spec in tree.ids::<ImportSpec>() {
        let Some(obj) = typed.info.import(spec) else {
            continue;
        };
        let Some(object) = store.objects.get(obj) else {
            continue;
        };
        let ObjKind::PkgName { imported } = object.kind else {
            continue;
        };
        if path(store, imported) != pkgpath {
            continue;
        }
        let name = store.names.get(object.name);
        if name == "." {
            if lookup(member).is_some_and(|(found, _)| found == file_scope) {
                return Some((String::new(), Vec::new()));
            }
        } else if lookup(name).is_some_and(|(_, found)| found == obj) {
            return Some((format!("{name}."), Vec::new()));
        }
    }
    let fresh = fresh_name(preferred, |name| lookup(name).is_some());
    let prefix = format!("{fresh}.");
    let base = pkgpath.rsplit('/').next().unwrap_or(pkgpath);
    let name = if fresh == preferred && fresh == base {
        ""
    } else {
        fresh.as_str()
    };
    Some((prefix, vec![import_edit(file, name, pkgpath)]))
}

/// x/tools' `FreshName`: `preferred`, or it with the first number from
/// 0 on that makes a name nothing at the place stands for.
fn fresh_name<F: Fn(&str) -> bool>(preferred: &str, taken: F) -> String {
    let mut name = preferred.to_owned();
    let mut next = 0;
    while taken(&name) {
        name = format!("{preferred}{next}");
        next += 1;
    }
    name
}

/// x/tools' `MaybeStdPackage`: no dot in the first segment of `path`,
/// which is not `testdata`.
fn maybe_std(path: &[u8]) -> bool {
    let first = path.split(|&byte| byte == b'/').next().unwrap_or(path);
    !first.contains(&b'.') && path != b"testdata"
}

/// x/tools' `AddImportEdits`: the import of `pkgpath` under `name`, or
/// under its own name where `name` is empty, into the group of imports
/// that is the first declaration of `file`, or as a declaration of its
/// own before that one.
fn import_edit(file: &File, name: &str, pkgpath: &str) -> Edit {
    let tree = file.tree();
    let mut new = quote(pkgpath);
    if !name.is_empty() {
        new = format!("{name} {new}");
    }
    let first = tree.list(tree.file().decls).first().copied();
    if let Some((specs, rparen)) = first.and_then(|decl| import_group(file, decl)) {
        let std_first = specs.first().filter(|_| maybe_std(pkgpath.as_bytes()));
        if let Some(&(pos, ref first_path)) = std_first {
            if !maybe_std(first_path) {
                new.push('\n');
            }
            new.push_str("\n\t");
            return Edit {
                start: pos,
                end: pos,
                new,
            };
        }
        let new = format!("\t{new}\n");
        return Edit {
            start: rparen,
            end: rparen,
            new,
        };
    }
    let before = first.map_or_else(|| tree.file().end, |decl| decl_start(tree, decl));
    let new = format!("import {new}\n\n");
    Edit {
        start: before,
        end: before,
        new,
    }
}

/// Where the declaration `decl` starts, with its doc comment.
fn decl_start(tree: &Tree, decl: DeclId) -> Pos {
    let doc = match decl.kind() {
        Decl::Gen(gen_decl) => tree.get(gen_decl).doc,
        Decl::Func(func) => tree.get(func).doc,
        Decl::Bad(_) => None,
    };
    doc.map_or_else(|| tree.pos(Node::Decl(decl)), |doc| tree.pos(doc))
}

/// The specs of the import declaration `decl` in parentheses, each
/// where it starts with the text of its path as written, and where
/// its parenthesis closes.
fn import_group(file: &File, decl: DeclId) -> Option<Group> {
    let tree = file.tree();
    let Decl::Gen(gen_decl) = decl.kind() else {
        return None;
    };
    let gen_decl = tree.get(gen_decl);
    if gen_decl.tok != Token::Import || !gen_decl.rparen.is_valid() {
        return None;
    }
    let specs = tree.list(gen_decl.specs).iter().filter_map(|&spec| {
        let Spec::Import(spec) = spec.kind() else {
            return None;
        };
        let spec = tree.get(spec);
        let path = tree.get(spec.path);
        let start = spec.name.map_or(path.pos, |name| tree.get(name).pos);
        Some((start, path.value(file.src()).into_owned()))
    });
    Some((specs.collect(), gen_decl.rparen))
}
