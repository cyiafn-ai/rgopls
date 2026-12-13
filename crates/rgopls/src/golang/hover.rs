//! What an editor shows for a selection in a Go file: gopls's
//! `golang.Hover`.
//!
//! This is `internal/golang/hover.go` as far as it is built: the
//! order in which gopls looks at a selection, the hover of a `return`
//! and the selections that have none. What gopls shows for anything
//! else is named by [`Unbuilt`].

use gocheck::FileInfo;
use goconstant::Kind;
use gofmt::{Config, Mode, Source, print_bare};
use gosyntax::ast::{BasicLit, Expr, Node, Pos, Stmt, StmtId, Tree};
use gosyntax::token::Token;
use protocol::{MapError, Range};

use super::File;
use super::definition::{self, beside_syntax};
use super::find::{function, innermost};
use super::objects;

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
    /// An expression that is no name and has a type.
    Expression,
    /// An expression that is no name and has a value: gopls shows
    /// the value, or the character that a literal stands for.
    Constant,
    /// A name that means an object.
    Object,
    /// A node of a mended tree that has no place in the file.
    Unplaced,
    /// A type that nests deeper than a thread has room to print.
    Deep,
}

/// What gopls tells of a selection: its `hoverResult`, as far as it
/// is built.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// What the selection is, as Go source text.
    pub signature: String,
}

/// How much of what is told an editor asks for: gopls's `HoverKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    /// One line.
    SingleLine,
    /// The signature alone.
    NoDocumentation,
    /// Everything, as JSON.
    Structured,
    /// The signature and the documentation, or the first sentence of
    /// it. Without documentation the two are one.
    Documentation,
}

impl Detail {
    /// The detail that the setting `hoverKind` names by `word`.
    #[must_use]
    pub fn named(word: &str) -> Self {
        match word {
            "SingleLine" => Self::SingleLine,
            "NoDocumentation" => Self::NoDocumentation,
            "Structured" => Self::Structured,
            _ => Self::Documentation,
        }
    }
}

impl Told {
    /// The text an editor shows, with `detail`, as Markdown if
    /// `markdown` is set: gopls's `formatHover`.
    #[must_use]
    pub fn text(&self, detail: Detail, markdown: bool) -> String {
        match detail {
            Detail::SingleLine => String::new(),
            Detail::Structured => {
                let mut out = String::from("{\"synopsis\":\"\",\"fullDocumentation\":\"\",");
                out.push_str("\"signature\":");
                json::write_str(&mut out, &self.signature);
                out.push_str(",\"singleLine\":\"\",\"symbolName\":\"\",");
                out.push_str("\"linkPath\":\"\",\"linkAnchor\":\"\"}");
                out
            }
            Detail::NoDocumentation | Detail::Documentation => {
                // gopls leaves an empty signature bare and takes the
                // line feeds off the ends of one: a `returns (...)`
                // is neither empty nor has it any.
                if markdown {
                    format!("```go\n{}\n```", self.signature)
                } else {
                    self.signature.clone()
                }
            }
        }
    }
}

/// What a selection gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hover {
    /// Nothing.
    Nothing,
    /// gopls's error.
    Failed(&'static str),
    /// What gopls tells, and the part of the file it is about.
    Told(Range, Told),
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
    Hover::Told(range, Told { signature })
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
fn at_node(file: &File, info: &FileInfo, path: &[Node]) -> Hover {
    let tree = file.tree();
    match path.last() {
        Some(&Node::Stmt(stmt)) if matches!(stmt.kind(), Stmt::Return(_)) => {
            return returned(file, path, stmt);
        }
        Some(Node::Stmt(_)) if in_type_switch(path) => {
            return Hover::Unbuilt(Unbuilt::TypeCase);
        }
        Some(&Node::Expr(x)) if !matches!(x.kind(), Expr::Ident(_)) => {
            let Some(typed) = info.type_of(x) else {
                return Hover::Nothing;
            };
            let shown = match (typed.value, x.kind()) {
                (None, _) => return Hover::Unbuilt(Unbuilt::Expression),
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
    match objects::at(tree, info, path) {
        Ok((_, Node::Expr(_))) => Hover::Unbuilt(Unbuilt::Object),
        Ok(_) | Err(_) => Hover::Nothing,
    }
}

/// Whether an import of `tree` holds the text from `start` up to
/// `end`: its name, if it has one, and its path.
fn in_import(tree: &Tree, start: Pos, end: Pos) -> bool {
    tree.all::<gosyntax::ast::ImportSpec>().iter().any(|spec| {
        let path = tree.get(spec.path);
        let from = spec.name.map_or(path.pos, |name| tree.get(name).pos);
        from <= start && end <= path.end
    })
}

/// What the selection `selection` in `file` gets, where `info` is
/// what the checker found in the file.
///
/// # Errors
///
/// gopls's, when the selection is not in the file.
pub fn of(file: &File, info: &FileInfo, selection: Range) -> Result<Hover, MapError> {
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
    Ok(at_node(file, info, &path))
}
