//! Renaming: gopls's `golang.PrepareRename` and `golang.Rename`.
//!
//! This is `internal/golang/rename.go` and `rename_check.go` as far as
//! one checked package and the store say. `crate::serve::rename` finds
//! the package and the files, and asks here.

mod check;
mod doc;
mod edits;
mod global;
mod imports;
mod kinds;
mod methods;
mod ordinary;
mod receivers;
mod satisfy;
mod signature;
mod uses;

use gocheck::FileInfo;
use gosyntax::ast::{Decl, FuncDecl, Id, Node, Pos, Spec};
use gosyntax::literal::quote;
use gotypes::{ObjId, ObjKind, PkgId, Store};
use protocol::Range;

use super::File;
use super::objects;

pub use self::check::{Conflict, Renamer};
pub use self::edits::Edit;
pub use self::global::{Across, across};
pub use self::imports::{Imported, imported};
pub use self::ordinary::{Ordinary, ordinary};
pub use self::receivers::receivers;
pub use self::signature::placeholder;

/// What packages name an object of another package by: the path of
/// that package and the object path in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The path of the package that declares the object.
    pub package: String,
    /// The object's path in that package.
    pub path: String,
}

/// An object that other packages can name, as a renaming looks for it
/// in each package that can: gopls's `renameExported`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    /// Where it is declared, in the store's row.
    pub pos: Pos,
    /// What packages name it by.
    pub target: Target,
    /// Whether packages that import its package through others can
    /// name it too, and not only those that import it directly.
    pub transitive: bool,
}

/// What a renaming is not built for yet, which rgopls refuses by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unbuilt {
    /// The `func` of a declaration, which changes its signature.
    Signature,
    /// What gopls answers with a place of its own or a crash.
    Odd,
}

/// Why a selection cannot be renamed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// gopls's words.
    Said(String),
    /// What is not built.
    Unbuilt(Unbuilt),
}

/// A checked file of the package a renaming works in.
#[derive(Clone, Copy, Debug)]
pub struct Unit<'a> {
    /// The file.
    pub file: &'a File,
    /// What the checker found in it.
    pub info: &'a FileInfo,
    /// How far its first byte stands into the store's row of
    /// positions.
    pub shift: u32,
}

/// The checked package a renaming works in.
#[derive(Clone, Copy, Debug)]
pub struct Package<'a> {
    /// Its files, in the order of the package.
    pub units: &'a [Unit<'a>],
    /// The store of its types.
    pub store: &'a Store,
    /// The package in the store.
    pub pkg: PkgId,
    /// The base name of the first file with a syntax error, or else
    /// of the file of the first type error, if the package has one.
    pub flaw: Option<&'a str>,
}

impl Package<'_> {
    /// The position `pos` of the file at `unit` in the store's row.
    fn lift(&self, unit: usize, pos: Pos) -> Pos {
        let shift = self.units.get(unit).map_or(0, |unit| unit.shift);
        if pos.is_valid() {
            pos.plus(shift)
        } else {
            Pos::NONE
        }
    }

    /// The file a position of the store is in, and the position in it.
    fn locate(&self, pos: Pos) -> Option<(usize, Pos)> {
        if !pos.is_valid() {
            return None;
        }
        let at = u32::try_from(pos.offset()).ok()?;
        self.units.iter().enumerate().find_map(|(index, unit)| {
            let len = u32::try_from(unit.file.src().len()).ok()?;
            let local = at.checked_sub(unit.shift).filter(|&local| local <= len)?;
            Some((index, Pos::at(local)))
        })
    }
}

/// The shift of each of the files `files` of a package whose first
/// file stands `base` positions into the store's row: one position
/// lies between two files.
#[must_use]
pub fn shifts<'f, I: IntoIterator<Item = &'f File>>(base: u32, files: I) -> Vec<u32> {
    let mut at = base;
    files
        .into_iter()
        .map(|file| {
            let shift = at;
            let len = u32::try_from(file.src().len()).unwrap_or(u32::MAX);
            at = at.saturating_add(len).saturating_add(1);
            shift
        })
        .collect()
}

/// What a selection renames: the objects, which share their name, and
/// the node that names them there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    /// The objects, the first the one named there.
    pub objects: Vec<ObjId>,
    /// The node that names them.
    pub node: Node,
}

/// The declaration whose `func` keyword holds the part from `start`
/// to `end` of the file, at its end too: gopls's `funcKeywordDecl`.
#[must_use]
pub fn func_keyword(
    path: &[Node],
    tree: &gosyntax::ast::Tree,
    (start, end): (Pos, Pos),
) -> Option<Id<FuncDecl>> {
    let decl = enclosing_func(path)?;
    let func = tree.get(tree.get(decl).ty).func_pos;
    (start >= func && end <= func.plus(4)).then_some(decl)
}

/// The innermost function declaration of `path`.
#[must_use]
pub fn enclosing_func(path: &[Node]) -> Option<Id<FuncDecl>> {
    path.iter().rev().find_map(|node| match node {
        Node::Decl(decl) => match decl.kind() {
            Decl::Func(func) => Some(func),
            Decl::Gen(_) | Decl::Bad(_) => None,
        },
        Node::Expr(_)
        | Node::Stmt(_)
        | Node::Spec(_)
        | Node::Field(_)
        | Node::FieldList(_)
        | Node::Comment(_)
        | Node::CommentGroup(_)
        | Node::File => None,
    })
}

/// What the selection whose innermost node `path` ends with renames.
///
/// That is gopls's `objectsAt`, or else the identifier whose doc
/// comment has its name there (`docCommentPosToIdent`). `object` is
/// gopls's word for an object where the identifier declares none.
///
/// # Errors
///
/// gopls's words where the selection names nothing.
pub fn subject(
    file: &File,
    info: &FileInfo,
    path: &[Node],
    part: (Pos, Pos),
    object: &str,
) -> Result<Subject, String> {
    let tree = file.tree();
    match objects::at(tree, info, path) {
        Ok((objects, node)) => Ok(Subject { objects, node }),
        Err(missing) => {
            let id = doc::ident_of_doc(file, path, part).ok_or_else(|| missing.words(file))?;
            let Some(obj) = info.def(id).and_then(gocheck::Declared::object) else {
                let name = String::from_utf8_lossy(tree.get(id).name(file.src()));
                return Err(format!(
                    "error fetching {object} for ident {}",
                    quote(&name)
                ));
            };
            Ok(Subject {
                objects: vec![obj],
                node: Node::Expr(id.into()),
            })
        }
    }
}

/// gopls's `checkRenamable` of the first object of `subject`, named
/// in the file at `unit` of `package`.
///
/// # Errors
///
/// gopls's words for what cannot be renamed.
pub fn renamable(package: &Package<'_>, unit: usize, subject: &Subject) -> Result<(), String> {
    let store = package.store;
    let tree = package.units.get(unit).map(|unit| unit.file.tree());
    let first = subject
        .objects
        .first()
        .and_then(|&obj| store.objects.get(obj));
    let (Some(tree), Some(object)) = (tree, first) else {
        return Ok(());
    };
    let name = store.names.get(object.name);
    if let ObjKind::Var { embedded: true, .. } = object.kind
        && package.lift(unit, tree.pos(subject.node)) != object.pos
    {
        return Err(
            "an embedded field must be renamed at its declaration (since it renames the type too)"
                .to_owned(),
        );
    }
    let unsafe_pkg = |pkg: PkgId| {
        store
            .packages
            .get(pkg)
            .is_some_and(|pkg| store.names.get(pkg.path) == "unsafe")
    };
    let built_in = matches!(object.kind, ObjKind::Builtin(_) | ObjKind::Nil)
        || object.pkg.is_none_or(unsafe_pkg);
    if built_in {
        return Err(format!("{name} is built in and cannot be renamed"));
    }
    if name == "_" {
        return Err("can't rename \"_\"".to_owned());
    }
    Ok(())
}

/// What gopls offers an editor to rename at a selection: the range
/// it names there and the text there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// The range of the name.
    pub range: Range,
    /// The text an editor shows to change.
    pub placeholder: String,
}

/// gopls's `PrepareRename` after the package clause: the `func` of a
/// declaration offers its signature, any other name itself. Nothing
/// where gopls offers nothing.
#[must_use]
pub fn prepare(package: &Package<'_>, unit: usize, part: (Pos, Pos)) -> Option<Prepared> {
    let file = package.units.get(unit)?.file;
    let info = package.units.get(unit)?.info;
    let tree = file.tree();
    let path = super::find::innermost(tree, file.src().len(), part.0, part.1);
    if let Some(decl) = func_keyword(&path, tree, part) {
        let func = tree.get(tree.get(decl).ty).func_pos;
        return Some(Prepared {
            range: file.range(func, func.plus(4))?,
            placeholder: placeholder(file, decl)?,
        });
    }
    let subject = subject(file, info, &path, part, "Object").ok()?;
    renamable(package, unit, &subject).ok()?;
    let object = package.store.objects.get(*subject.objects.first()?)?;
    let start = tree.pos(subject.node);
    let import = matches!(subject.node, Node::Spec(spec) if matches!(spec.kind(), Spec::Import(_)));
    let end = if import {
        start
    } else {
        tree.end(subject.node)
    };
    Some(Prepared {
        range: file.range(start, end)?,
        placeholder: package.store.names.get(object.name).to_owned(),
    })
}

/// Whether `name` is an identifier that a renaming may give: gopls's
/// `isValidIdentifier`, for which `_` is none.
#[must_use]
pub fn is_valid_identifier(name: &str) -> bool {
    if name.is_empty() || name == "_" {
        return false;
    }
    let letter = |ch: char| {
        ch.is_ascii_alphabetic() || ch == '_' || (!ch.is_ascii() && gounicode::is_letter(ch))
    };
    let digit = |ch: char| ch.is_ascii_digit() || (!ch.is_ascii() && gounicode::is_digit(ch));
    let valid = name
        .chars()
        .enumerate()
        .all(|(at, ch)| letter(ch) || (at > 0 && digit(ch)));
    valid && !gosyntax::token::is_keyword(name)
}
