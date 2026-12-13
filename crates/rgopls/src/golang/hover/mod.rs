//! What an editor shows for a selection in a Go file: gopls's
//! `golang.Hover`.
//!
//! This is `internal/golang/hover.go` as far as it is built: the
//! order in which gopls looks at a selection, the hover of a `return`
//! and of an expression that is no name and no constant, and the
//! selections that have none. What gopls shows for anything else is
//! named by [`Unbuilt`].

mod decl;
mod expr;
mod field;
mod name;
mod signature;
mod size;
mod told;

use gocheck::FileInfo;
use goconstant::Kind;
use gofmt::{Config, Mode, Source, print_bare};
use gosyntax::ast::{BasicLit, Expr, ImportSpec, Node, Pos, Stmt, StmtId, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::token::Token;
use gotypes::{PkgId, Store};
use protocol::{MapError, Range};

pub use name::{Belongs, Declaring, Sources};
pub use told::{Detail, Form, Format, Told};

use super::File;
use super::definition::{self, beside_syntax};
use super::find::{function, innermost};
use super::objects;

/// The types of the package of a file.
#[derive(Clone, Copy, Debug)]
pub struct Types<'a> {
    /// Where the types are.
    pub store: &'a Store,
    /// The package of the file.
    pub pkg: PkgId,
    /// Where the objects are declared.
    pub sources: &'a dyn Sources,
}

/// What gopls shows that is not built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unbuilt {
    /// The name of the package in its clause.
    Package,
    /// A directive or a doc link: see [`definition::Unbuilt`].
    Beside(definition::Unbuilt),
    /// An import.
    Import,
    /// A `case` or `default` of a type switch.
    TypeCase,
    /// An expression that is no name and has a value: gopls shows
    /// the value, or the character that a literal stands for.
    Constant,
    /// A name that means a type or a package.
    Object,
    /// A built-in, which gopls shows from the file of the built-ins.
    Builtin,
    /// A use of a function with type parameters, where gopls shows the
    /// signature of the instance.
    Generic,
    /// A name whose doc comment may hold a doc link, which gopls
    /// resolves to a place.
    DocLinks,
    /// An exported name of the standard library, which gopls tells the
    /// Go version of.
    Std,
    /// A node of a mended tree that has no place in the file.
    Unplaced,
    /// A type that nests deeper than a thread has room to print.
    Deep,
}

/// What a selection gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hover {
    /// Nothing.
    Nothing,
    /// gopls's error.
    Failed(&'static str),
    /// What gopls tells, and the part of the file it is about.
    Told(Range, Box<Told>),
    /// What is not built.
    Unbuilt(Unbuilt),
}

/// The hover of the `return` that `path` ends with: the types of the
/// results of the innermost function around it, each as Go prints it
/// with a file set of its own. Nothing in a function without results.
fn returned(file: &File, path: &[Node], stmt: StmtId) -> Hover {
    let tree = file.tree();
    let mut around = path.iter().rev();
    let func = around.find_map(|&node| function(tree, node));
    let Some(results) = func.and_then(|(ty, _)| ty.results) else {
        return Hover::Nothing;
    };
    let node = Node::Stmt(stmt);
    let Some(range) = file.range(tree.pos(node), tree.end(node)) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let config = Config {
        mode: Mode::NONE,
        tabwidth: 0,
        indent: 0,
    };
    let source = Source {
        src: file.src(),
        tree,
        // A printer without the file set of the file asks for no line.
        lines: &[],
    };
    let mut signature = Vec::from(b"returns (");
    for (at, field) in tree.list(tree.get(results).list).iter().enumerate() {
        if at > 0 {
            signature.extend_from_slice(b", ");
        }
        let Ok(ty) = print_bare(config, source, field.ty) else {
            return Hover::Unbuilt(Unbuilt::Deep);
        };
        signature.extend_from_slice(&ty);
    }
    signature.push(b')');
    let signature = String::from_utf8_lossy(&signature).into_owned();
    let told = Told {
        signature,
        ..Told::default()
    };
    Hover::Told(range, Box::new(told))
}

/// Whether the statement that `path` ends with is a clause of a type
/// switch.
const fn in_type_switch(path: &[Node]) -> bool {
    let [.., Node::Stmt(switch), _, Node::Stmt(clause)] = path else {
        return false;
    };
    matches!(clause.kind(), Stmt::Case(_)) && matches!(switch.kind(), Stmt::TypeSwitch(_))
}

/// Whether gopls tells anything of the literal `lit` of `file`, whose
/// value is of the kind `kind`: of a character, of a whole number
/// that is written to another base than ten, which it tells in
/// decimal, and of a string with a backslash, where the selection
/// may be at an escape sequence. Other literals say what they are.
fn told_of(file: &File, lit: BasicLit, kind: Kind) -> bool {
    let text = lit.value(file.src());
    match (kind, lit.kind) {
        (Kind::Int, Token::Char) => true,
        (Kind::Int, Token::Int) => {
            let based = [b"0x", b"0X", b"0o", b"0O", b"0b", b"0B"];
            text.len() >= 3 && based.iter().any(|base| text.starts_with(*base))
        }
        (Kind::String, _) => text.contains(&b'\\'),
        _ => false,
    }
}

/// The hover of the innermost node `path` ends with, after the
/// package clause, the directives, the doc links and the imports.
fn at_node(file: &File, info: &FileInfo, types: Types<'_>, path: &[Node]) -> Hover {
    let tree = file.tree();
    match path.last() {
        Some(&Node::Stmt(stmt)) if matches!(stmt.kind(), Stmt::Return(_)) => {
            return returned(file, path, stmt);
        }
        Some(Node::Stmt(_)) if in_type_switch(path) => {
            return Hover::Unbuilt(Unbuilt::TypeCase);
        }
        Some(&Node::Expr(x)) if !matches!(x.kind(), Expr::Ident(_)) => {
            let Some(found) = info.type_of(x) else {
                return Hover::Nothing;
            };
            let shown = match (found.value, x.kind()) {
                (None, _) => return expr::typed(file, types, x, found.typ),
                (Some(value), Expr::BasicLit(lit)) => told_of(file, tree.get(lit), value.kind()),
                (Some(_), _) => true,
            };
            return if shown {
                Hover::Unbuilt(Unbuilt::Constant)
            } else {
                Hover::Nothing
            };
        }
        _ => {}
    }
    if let Ok((found, Node::Expr(x))) = objects::at(tree, info, path)
        && let Expr::Ident(id) = x.kind()
    {
        name::named(file, info, types, (id, &found), path)
    } else {
        Hover::Nothing
    }
}

/// The imports of `file` that have a name other than `_`: the import
/// path and the name, as x/tools' `FileQualifier` gathers them.
fn renamed(file: &File) -> Vec<(String, String)> {
    let (tree, src) = (file.tree(), file.src());
    let named = |spec: &ImportSpec| {
        let name = tree.get(spec.name?).name(src);
        let path = tree.get(spec.path).value(src);
        // A path that is no string literal is the empty path there,
        // which no package has.
        let path = unquote_bytes(&path).ok()?;
        (name != b"_").then(|| {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (text(&path), text(name))
        })
    };
    tree.all::<ImportSpec>().iter().filter_map(named).collect()
}

/// Whether an import of `tree` holds the text from `start` up to
/// `end`: its name, if it has one, and its path.
fn in_import(tree: &Tree, start: Pos, end: Pos) -> bool {
    tree.all::<ImportSpec>().iter().any(|spec| {
        let path = tree.get(spec.path);
        let from = spec.name.map_or(path.pos, |name| tree.get(name).pos);
        from <= start && end <= path.end
    })
}

/// What the selection `selection` in `file` gets, where `info` is
/// what the checker found in the file and `types` the types of its
/// package.
///
/// # Errors
///
/// gopls's, when the selection is not in the file.
pub fn of(
    file: &File,
    info: &FileInfo,
    types: Types<'_>,
    selection: Range,
) -> Result<Hover, MapError> {
    let (start, end) = file.mapper().range_offsets(selection)?;
    let pos = |offset: usize| Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
    let (start, end) = (pos(start), pos(end));
    let tree = file.tree();
    let named = tree.file().name.map(|name| tree.get(name));
    if named.is_some_and(|name| name.pos <= start && end <= name.end()) {
        return Ok(Hover::Unbuilt(Unbuilt::Package));
    }
    if let Some(unbuilt) = beside_syntax(file, selection, start, end) {
        return Ok(Hover::Unbuilt(Unbuilt::Beside(unbuilt)));
    }
    let path = innermost(tree, file.src().len(), start, end);
    if path.is_empty() {
        return Ok(Hover::Failed("hover position not within file"));
    }
    if in_import(tree, start, end) {
        return Ok(Hover::Unbuilt(Unbuilt::Import));
    }
    Ok(at_node(file, info, types, &path))
}
