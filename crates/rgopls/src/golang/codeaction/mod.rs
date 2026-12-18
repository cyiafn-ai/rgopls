//! The code actions of a part of a Go file: gopls's
//! `golang.CodeActions` with its producers, as far as they are built.
//!
//! gopls asks each producer whose kind the request enables, in the
//! order of [`KINDS`], and lists what each offers in that order.
//! `serve::codeaction` reads the request and writes the answer.

mod addimport;
mod assigned;
mod cases;
mod extract;
mod fill;
pub mod fixes;
mod imports;
mod inline;
mod insert;
mod invert;
mod lines;
mod params;
mod rewrite;
mod same;
mod source;
mod variable;

pub use imports::unparsed;

use gocheck::FileInfo;
use gosyntax::ast::{Decl, FuncDecl, Id, Node, Pos};
use gotypes::{PkgId, ScopeId, Store};
use protocol::Range;

use super::File;
use crate::metadata::Package;

/// The kinds of the producers of gopls, in the order it asks them:
/// `codeActionProducers`.
pub const KINDS: [&str; 35] = [
    "quickfix",
    "source.organizeImports",
    "source.addTest",
    "source.assembly",
    "source.doc",
    "source.freesymbols",
    "source.splitPackage",
    "source.test",
    "source.toggleCompilerOptDetails",
    "refactor.extract.function",
    "refactor.extract.method",
    "refactor.extract.toNewFile",
    "refactor.extract.constant",
    "refactor.extract.variable",
    "refactor.extract.constant-all",
    "refactor.extract.variable-all",
    "refactor.inline.call",
    "refactor.inline.variable",
    "refactor.move.moveType",
    "refactor.move.moveDeclaration",
    "refactor.rewrite.changeQuote",
    "refactor.rewrite.fillStruct",
    "refactor.rewrite.fillSwitch",
    "refactor.rewrite.implementInterface",
    "refactor.rewrite.invertIf",
    "refactor.rewrite.joinLines",
    "refactor.rewrite.removeUnusedParam",
    "refactor.rewrite.moveParamLeft",
    "refactor.rewrite.moveParamRight",
    "refactor.rewrite.splitLines",
    "refactor.rewrite.eliminateDotImport",
    "refactor.rewrite.addTags",
    "refactor.rewrite.removeTags",
    "gopls.dragonSlayer",
    "gopls.doc.features",
];

/// The kind gopls offers only when a request names it exactly.
pub const TEST: &str = "source.test";

/// Whether the producer of `kind` needs the checked package of the
/// file: gopls's `needPkg`.
#[must_use]
pub fn needs_package(kind: &str) -> bool {
    !matches!(
        kind,
        "source.organizeImports"
            | "source.freesymbols"
            | "source.toggleCompilerOptDetails"
            | "refactor.extract.function"
            | "refactor.extract.method"
            | "refactor.extract.toNewFile"
            | "refactor.rewrite.changeQuote"
            | "refactor.rewrite.invertIf"
            | "gopls.dragonSlayer"
            | "gopls.doc.features"
    )
}

/// The kinds that only read, which gopls offers in a generated file
/// too, with the one fix it allows there.
#[must_use]
pub fn kept_in_generated(kind: &str) -> bool {
    matches!(
        kind,
        "source.test"
            | "source.doc"
            | "source.freesymbols"
            | "source.splitPackage"
            | "source.assembly"
            | "gopls.doc.features"
            | "source.toggleCompilerOptDetails"
            | "source.organizeImports"
    )
}

/// A command that a code action runs, or that the editor resolves into
/// edits: gopls's `protocol.Command`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// What the editor shows.
    pub title: String,
    /// The name of the command, such as `gopls.add_test`.
    pub name: &'static str,
    /// The arguments, in order.
    pub arguments: Vec<Argument>,
}

/// An argument of a [`Command`], which `serve::codeaction` writes as
/// JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    /// A JSON string.
    Text(String),
    /// The location of the request: its URI and range.
    Location,
    /// gopls's `DocArgs`: the location of the request, shown.
    Doc,
    /// gopls's `ApplyFixArgs` for the fix of this name, at the location
    /// of the request.
    Fix(&'static str),
    /// gopls's `ModifyTagsArgs` at the location of the request: it adds
    /// `json` tags, or it clears the tags.
    Tags {
        /// Whether it adds.
        add: bool,
    },
    /// gopls's `ChangeSignatureArgs` at the location of the request:
    /// the parameters of the new signature by their old indexes, and
    /// how many results it keeps in their order.
    Signature {
        /// The old index of each new parameter.
        params: Vec<usize>,
        /// How many results there are.
        results: usize,
    },
}

/// What a code action does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// It runs the command.
    Command(Command),
    /// It runs the command, or, for an editor that resolves edits, it
    /// carries the command for the editor to resolve into edits later.
    Resolvable(Command),
    /// It edits the file of the request.
    Edit(Vec<(Range, String)>),
}

/// A code action: gopls's `protocol.CodeAction`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// What the editor shows.
    pub title: String,
    /// The kind of its producer.
    pub kind: &'static str,
    /// What it does.
    pub how: How,
}

/// What a producer that is not built would have to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unbuilt(pub &'static str);

/// The checked package of the file, for the producers that need it.
#[derive(Clone, Copy)]
pub struct Typed<'a> {
    /// What the checker found in the file.
    pub info: &'a FileInfo,
    /// The types and objects.
    pub store: &'a Store,
    /// The package among the types.
    pub pkg: PkgId,
    /// What the `go` command listed of the package.
    pub package: &'a Package,
    /// Whether a file of the package has a syntax error or the package
    /// a type error.
    pub flawed: bool,
}

impl Typed<'_> {
    /// The scope of the file, and how far the file stands into the
    /// store's row of positions: the store's position of a position
    /// of the file is that much further.
    ///
    /// # Errors
    ///
    /// [`Unbuilt`] for a file whose scope has no place.
    fn placed(&self) -> Result<(ScopeId, u32), Unbuilt> {
        let unplaced = Unbuilt("a file without a place in the store");
        let file_scope = self.info.scope().ok_or(unplaced)?;
        let start = self.store.scopes.get(file_scope).ok_or(unplaced)?.pos();
        // The scope of a file starts at its first byte.
        let shift = u32::try_from(start.offset())
            .ok()
            .filter(|_| start.is_valid())
            .ok_or(unplaced)?;
        Ok((file_scope, shift))
    }
}

impl std::fmt::Debug for Typed<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Typed")
            .field("pkg", &self.pkg)
            .finish_non_exhaustive()
    }
}

/// What the session says that a producer reads.
#[derive(Clone, Copy, Debug)]
pub struct Session<'a> {
    /// The URI of the file, as the editor wrote it.
    pub uri: &'a str,
    /// The number of the view, as text.
    pub view: &'a str,
    /// The processor the view builds for.
    pub goarch: &'a str,
    /// The directory of the first file the compiler reads of the
    /// narrowest package of the file, if the file has one.
    pub package_dir: Option<&'a str>,
    /// Whether the editor asks the user questions: gopls's
    /// `supportsDialog`, for any question.
    pub dialogs: bool,
    /// The settings `moveType` and `moveDeclaration`.
    pub moves: (bool, bool),
    /// The setting `local`: the prefixes of the imports goimports puts
    /// last.
    pub local: &'a str,
}

/// What a request asks of the producers.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    /// The file.
    pub file: &'a File,
    /// The range of the request, as the editor wrote it.
    pub range: Range,
    /// The part of the file the range is.
    pub span: (Pos, Pos),
    /// Whether the request came with diagnostics.
    pub diagnosed: bool,
    /// Whether the editor asks by itself, not the user: the trigger
    /// kind `Automatic`.
    pub automatic: bool,
    /// What the session says.
    pub session: Session<'a>,
    /// The checked package, for a producer that needs it.
    pub typed: Option<Typed<'a>>,
}

/// A fix through `gopls.apply_fix`, at the location of the request.
fn fix(kind: &'static str, title: &str, name: &'static str) -> Action {
    Action {
        title: title.to_owned(),
        kind,
        how: How::Resolvable(Command {
            title: title.to_owned(),
            name: "gopls.apply_fix",
            arguments: vec![Argument::Fix(name)],
        }),
    }
}

/// The function declaration that `node` is, if it is one.
const fn func_decl(node: Node) -> Option<Id<FuncDecl>> {
    let Node::Decl(decl) = node else {
        return None;
    };
    let Decl::Func(decl) = decl.kind() else {
        return None;
    };
    Some(decl)
}

impl Ask<'_> {
    /// The nodes from the file down to the innermost one that holds the
    /// selection: x/tools' `Cursor.FindByPos`.
    fn path(&self) -> Vec<Node> {
        let (start, end) = self.span;
        super::find::innermost(self.file.tree(), self.file.src().len(), start, end)
    }

    /// That path, with the first and the last node wholly in the
    /// selection: x/tools' `astutil.Select`.
    fn select(&self) -> super::find::Selected {
        let (start, end) = self.span;
        super::find::select(self.file.tree(), self.file.src().len(), start, end)
    }

    /// The nodes from the file down to `node`, a node of the file.
    fn ancestors(&self, node: Node) -> Vec<Node> {
        ancestors(self.file, node)
    }
}

/// The nodes from `file` down to `node`, a node of the file.
fn ancestors(file: &File, node: Node) -> Vec<Node> {
    let tree = file.tree();
    let (start, end) = (tree.pos(node), tree.end(node));
    let mut path = super::find::innermost(tree, file.src().len(), start, end);
    let at = path.iter().rposition(|&one| one == node);
    path.truncate(at.map_or(0, |at| at + 1));
    path
}

impl std::fmt::Debug for Ask<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ask")
            .field("range", &self.range)
            .field("span", &self.span)
            .field("session", &self.session)
            .field("typed", &self.typed)
            .finish_non_exhaustive()
    }
}

/// What the producer of `kind` offers for `ask`.
///
/// # Errors
///
/// [`Unbuilt`] where the producer is not built for the request.
pub fn produce(kind: &'static str, ask: &Ask<'_>) -> Result<Vec<Action>, Unbuilt> {
    let typed = || ask.typed.ok_or(Unbuilt("a checked package"));
    match kind {
        "quickfix" => {
            if ask.diagnosed {
                return Err(Unbuilt("quick fixes for diagnostics"));
            }
            Ok(Vec::new())
        }
        "source.organizeImports" => imports::organize(ask),
        "source.addTest" => Ok(source::add_test(ask, typed()?)),
        "source.assembly" => Ok(source::assembly(ask, typed()?)),
        "source.doc" => Ok(source::doc(ask, typed()?)),
        "source.freesymbols" => Ok(source::free_symbols(ask)),
        "source.splitPackage" => Ok(source::split_package(ask, typed()?)),
        "source.test" => source::test(ask),
        "source.toggleCompilerOptDetails" => Ok(source::toggle_details(ask)),
        "refactor.extract.function" | "refactor.extract.method" => Ok(extract::function(ask, kind)),
        "refactor.extract.toNewFile" => Ok(extract::to_new_file(ask)),
        "refactor.extract.constant" | "refactor.extract.variable" => {
            Ok(extract::variable(ask, typed()?, kind))
        }
        "refactor.extract.constant-all" | "refactor.extract.variable-all" => {
            Ok(extract::every(ask, typed()?, kind))
        }
        "refactor.inline.call" => Ok(inline::call(ask, typed()?)),
        "refactor.inline.variable" => inline::variable(ask, typed()?),
        "refactor.rewrite.fillStruct" => fill::structs(ask, typed()?),
        "refactor.rewrite.fillSwitch" => cases::switches(ask, typed()?),
        "refactor.rewrite.joinLines" | "refactor.rewrite.splitLines" => Ok(lines::lines(ask, kind)),
        "refactor.rewrite.removeUnusedParam"
        | "refactor.rewrite.moveParamLeft"
        | "refactor.rewrite.moveParamRight" => Ok(params::params(ask, typed()?, kind)),
        "refactor.move.moveType" | "refactor.move.moveDeclaration" => {
            let on = if kind == "refactor.move.moveType" {
                ask.session.moves.0
            } else {
                ask.session.moves.1 && ask.session.dialogs
            };
            if on {
                return Err(Unbuilt("moves of declarations"));
            }
            Ok(Vec::new())
        }
        "refactor.rewrite.changeQuote" => Ok(rewrite::change_quote(ask)),
        "refactor.rewrite.implementInterface" | "gopls.dragonSlayer" => {
            if ask.session.dialogs {
                return Err(Unbuilt("dialogs with the user"));
            }
            Ok(Vec::new())
        }
        "refactor.rewrite.invertIf" => Ok(invert::invert_if(ask)),
        "refactor.rewrite.eliminateDotImport" => rewrite::dot_import(ask),
        "refactor.rewrite.addTags" | "refactor.rewrite.removeTags" => rewrite::tags(ask, kind),
        "gopls.doc.features" => Ok(vec![source::features()]),
        _ => Err(Unbuilt(kind)),
    }
}
