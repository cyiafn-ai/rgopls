//! What an editor may insert at a place in a Go file: gopls's
//! `internal/golang/completion`, as far as it is built. `complete`
//! answers one request, the server turns its items into the JSON of
//! the protocol.

mod builtin;
mod candidate;
mod collect;
mod deep;
mod docs;
mod format;
mod infer;
mod keywords;
mod labels;
mod lexical;
mod matching;
mod mods;
mod place;
mod postfix;
mod printf;
mod snippet;
mod statements;
mod surround;
mod typeargs;
mod typenames;
mod types;
mod unimported;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gocheck::FileInfo;
use gosyntax::ast::{Node, Pos, Tree};
use gotypes::{MethodSet, ObjId, PkgId, ScopeId, Spelling, Store, Type, TypeId, settled};
use protocol::{MapError, Position, Range};

use super::File;
use super::goimports::{Declined, Prefix};
use candidate::{Made, Obj};
use collect::collect;
use deep::Deep;
use deep::deep_search;
use infer::Inference;
use infer::expected_candidate;
use place::{FuncInfo, LitInfo};
use statements::add_statement_candidates;
use surround::{Matcher, Surrounding as Selected};
use surround::{containing_ident, set_surrounding, surrounding};

pub use docs::documentation;
pub use surround::Surrounding;

/// How the prefix before the place picks candidates: gopls's setting
/// `matcher`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matching {
    /// gopls's fuzzy matcher, the default.
    Fuzzy,
    /// A label that starts with the prefix.
    CaseSensitive,
    /// A label that starts with the prefix in lower case.
    CaseInsensitive,
}

/// The switches of the settings and abilities of the editor that a
/// completion reads, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switches(u16);

impl Switches {
    /// Candidates are searched below the names in scope:
    /// `deepCompletion`.
    pub const DEEP: Self = Self(1);
    /// Packages that the file does not import are offered:
    /// `completeUnimported`.
    pub const UNIMPORTED: Self = Self(1 << 1);
    /// Items carry documentation: `completionDocumentation` unless
    /// `hoverKind` is `NoDocumentation`.
    pub const DOCUMENTATION: Self = Self(1 << 2);
    /// That documentation is whole rather than its first sentence:
    /// `hoverKind` is `FullDocumentation`.
    pub const FULL_DOCUMENTATION: Self = Self(1 << 3);
    /// Snippets hold placeholders: `usePlaceholders`.
    pub const PLACEHOLDERS: Self = Self(1 << 4);
    /// The editor takes snippets.
    pub const SNIPPETS: Self = Self(1 << 5);
    /// Postfix snippets are offered: `experimentalPostfixCompletions`.
    pub const POSTFIX: Self = Self(1 << 6);
    /// A function is inserted with its call: `completeFunctionCalls`.
    pub const FUNCTION_CALLS: Self = Self(1 << 7);

    /// These switches and `other`.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every switch of `other` is on.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// The settings and abilities of the editor that a completion reads:
/// gopls's `completionOptions`.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// How the prefix picks candidates.
    pub matching: Matching,
    /// What is on.
    pub switches: Switches,
}

impl Options {
    /// Whether the switch `switch` is on.
    const fn has(self, switch: Switches) -> bool {
        self.switches.has(switch)
    }
}

/// What kind of thing an item inserts, as the protocol numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Text.
    Text,
    /// A method.
    Method,
    /// A function.
    Function,
    /// A field.
    Field,
    /// A variable.
    Variable,
    /// A type that is neither a struct nor an interface.
    Class,
    /// An interface type.
    Interface,
    /// A package.
    Module,
    /// A keyword.
    Keyword,
    /// A snippet.
    Snippet,
    /// A constant or a label.
    Constant,
    /// A struct type.
    Struct,
}

impl Kind {
    /// The number the protocol gives the kind.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Text => 1,
            Self::Method => 2,
            Self::Function => 3,
            Self::Field => 5,
            Self::Variable => 6,
            Self::Class => 7,
            Self::Interface => 8,
            Self::Module => 9,
            Self::Keyword => 14,
            Self::Snippet => 15,
            Self::Constant => 21,
            Self::Struct => 22,
        }
    }
}

/// What an item shows beside its label: the protocol's
/// `CompletionItemLabelDetails`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelDetails {
    /// What follows the label at once.
    pub detail: String,
    /// What follows after a gap.
    pub description: String,
}

/// One thing an editor may insert: gopls's `CompletionItem`.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What the editor lists.
    pub label: String,
    /// The text to insert.
    pub insert_text: String,
    /// The text to insert as a snippet, where it differs from the
    /// text.
    pub snippet: Option<String>,
    /// What the editor shows beside the label.
    pub detail: String,
    /// The parts of the detail.
    pub label_details: Option<LabelDetails>,
    /// The kind.
    pub kind: Kind,
    /// How well it fits.
    pub score: f64,
    /// How many selections are on the way to it.
    pub depth: usize,
    /// The doc comment of what it names, as text: the server reads it
    /// for the object `documented`.
    pub documentation: String,
    /// The object whose documentation the item shows, if any.
    pub documented: Option<ObjId>,
    /// Whether that comment says what it names is deprecated.
    pub deprecated: bool,
    /// The edits that import the package the item needs, as ranges of
    /// the file and their new text.
    pub import_edits: ImportEdits,
    /// Text to insert at places of the file other than the name, each
    /// at its place.
    pub edits: Vec<(Pos, String)>,
    /// Whether what it names is a slice.
    pub is_slice: bool,
}

impl Item {
    /// An item with only a label, a text, a kind and a score.
    const fn plain(label: String, insert_text: String, kind: Kind, score: f64) -> Self {
        Self {
            label,
            insert_text,
            snippet: None,
            detail: String::new(),
            label_details: None,
            kind,
            score,
            depth: 0,
            documentation: String::new(),
            documented: None,
            deprecated: false,
            import_edits: Vec::new(),
            edits: Vec::new(),
            is_slice: false,
        }
    }

    /// The snippet, or the text where there is none: gopls's
    /// `CompletionItem.Snippet`.
    #[must_use]
    pub fn snippet(&self) -> &str {
        self.snippet.as_deref().unwrap_or(&self.insert_text)
    }
}

/// What a completion request gets.
#[derive(Clone, Debug, PartialEq)]
pub enum Completion {
    /// No items, as gopls answers where it has none.
    Nothing,
    /// No items, as gopls answers where the position is not in the
    /// file, which it logs.
    Failed(MapError),
    /// The items, best first, and the name around the place.
    Listed(Vec<Item>, Surrounding),
    /// What gopls offers here is not built.
    Unbuilt(&'static str),
    /// The answer offers packages the file does not import, and the
    /// sources have no `unimported` yet: goimports reads the Go
    /// environment first. Asked again with it, the answer comes.
    Unread,
}

/// The edits that import a package, each a range of the part of the
/// file goimports formats and the text that goes there.
pub type ImportEdits = Vec<(Range, String)>;

/// What a completion needs of the server about other files.
#[derive(Debug, Default)]
pub struct Sources {
    /// The file that stands for Go's `builtin.go`, if the view has it.
    pub builtin: Option<Arc<File>>,
    /// The package paths of the packages that the package of the file
    /// imports: gopls's `DepsByPkgPath`.
    pub deps: Vec<String>,
    /// What the packages the file does not import are offered from,
    /// once goimports has read the Go environment.
    pub unimported: Option<Unimported>,
}

/// A package of the view that the file may import: the package path,
/// the name and how relevant goimports finds it (`ScoreImportPaths`),
/// where that is known.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    /// The package path.
    pub path: String,
    /// The name.
    pub name: String,
    /// goimports' relevance.
    pub relevance: Option<f64>,
}

/// What packages the file does not import are offered from.
///
/// They are the packages of the view that are no test variants and no
/// commands (gopls's `AllMetadata`), the standard library, and what
/// goimports scans besides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unimported {
    /// The packages of the view.
    pub known: Vec<Known>,
    /// Why goimports' scan of the directories of modules may find a
    /// package that is not built here, if it may.
    pub beyond: Option<&'static str>,
    /// `GOROOT`.
    pub goroot: String,
    /// The path of the file.
    pub file: String,
}

/// What a completion is asked: the place in the file, what the checker
/// found in it, its package and the options.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    /// The file.
    pub file: &'a File,
    /// What the checker found in it.
    pub info: &'a FileInfo,
    /// Its package in the store.
    pub pkg: PkgId,
    /// The place.
    pub position: Position,
    /// The options.
    pub options: Options,
    /// The rest of the server.
    pub sources: &'a Sources,
    /// Whether the file is a test file, whose name ends in `_test.go`.
    pub test_file: bool,
}

/// The items at the place `asked` names: gopls's `Completion`. The
/// store gets the pointer, slice and array types the answer makes.
#[must_use]
pub fn complete(store: &mut Store, asked: Asked<'_>) -> Completion {
    loop {
        let (completion, needs) = settled(store, |store| once(store, asked));
        if needs.is_empty() {
            return completion;
        }
        for typ in needs {
            store.types.kept(typ);
        }
    }
}

/// The items, and the types the answer needed that the store did not
/// have yet: with them the answer is asked again.
fn once(store: &Store, asked: Asked<'_>) -> (Completion, Vec<Type>) {
    let mut completer = match collect::new(store, asked) {
        Ok(completer) => completer,
        Err(answer) => return (answer.into(), Vec::new()),
    };
    let completion = completer.run();
    let completion = if completer.unread {
        Completion::Unread
    } else {
        completer.unbuilt.map_or(completion, Completion::Unbuilt)
    };
    (completion, completer.needs)
}

/// The method sets asked for, by the type and whether they are of a
/// pointer to it.
type MethodSets = HashMap<(TypeId, bool), Arc<MethodSet>>;

/// The state of one completion: gopls's `completer`.
#[derive(Debug)]
struct Completer<'a> {
    /// The store.
    store: &'a Store,
    /// The file.
    file: &'a File,
    /// What the checker found in it.
    info: &'a FileInfo,
    /// The rest of the server.
    sources: &'a Sources,
    /// The package of the file.
    pkg: PkgId,
    /// What a position of the file adds to be one of the store.
    shift: u32,
    /// The names the file gives its imports.
    renamed: Vec<(String, String)>,
    /// The options.
    opts: Options,
    /// The Go version of the file.
    goversion: String,
    /// The place.
    pos: Pos,
    /// The nodes around the byte before the place, innermost first.
    path: Vec<Node>,
    /// The scope of each node of the path, then the package scope and
    /// the universe.
    scopes: Vec<Option<ScopeId>>,
    /// The objects that got an item.
    seen: HashSet<Obj>,
    /// The items.
    items: Vec<Item>,
    /// The name around the place.
    surrounding: Option<Selected>,
    /// The name before a dot that the broken tree lost.
    inferred_selector: Option<String>,
    /// What candidates should be.
    inference: Inference,
    /// The function around the place.
    enclosing_func: Option<FuncInfo>,
    /// The composite literal around the place.
    enclosing_lit: Option<LitInfo>,
    /// The state of the deep search.
    deep: Deep,
    /// How labels match the prefix.
    matcher: Matcher,
    /// The method sets asked for so far.
    method_sets: MethodSets,
    /// The objects of each package of the standard library that are
    /// too new for the file, as far as asked for.
    too_new: HashMap<PkgId, HashSet<ObjId>>,
    /// The objects made up for candidates.
    made: Vec<Made>,
    /// The types the answer needs that the store does not have.
    needs: Vec<Type>,
    /// What gopls offers here that is not built, if anything.
    unbuilt: Option<&'static str>,
    /// Whether the answer offers packages the file does not import
    /// while the sources do not say what from.
    unread: bool,
    /// The part of the file goimports formats, read the first time an
    /// item adds an import.
    import_prefix: Option<Result<Prefix, Declined>>,
}

impl<'a> Completer<'a> {
    /// The tree of the file.
    const fn tree(&self) -> &'a Tree {
        self.file.tree()
    }

    /// The text of the file.
    fn src(&self) -> &'a [u8] {
        self.file.src()
    }

    /// How the file writes the packages of types.
    fn spelling(&self) -> Spelling<'_> {
        Spelling::file(self.pkg, &self.renamed)
    }

    /// Notes that gopls offers something here that is not built.
    fn refuse(&mut self, unbuilt: &'static str) {
        self.unbuilt.get_or_insert(unbuilt);
    }

    /// The pointer, slice or array type `typ` from the store, or
    /// nothing where the store lacks it: the answer then asks for it.
    fn made_type(&mut self, typ: Type) -> Option<TypeId> {
        let found = self.store.types.found_kept(typ);
        if found.is_none() {
            self.needs.push(typ);
        }
        found
    }

    /// A position of the file as the store has it.
    const fn stored(&self, pos: Pos) -> Pos {
        pos.plus(self.shift)
    }

    /// The candidates after the deep searches, sorted: gopls's
    /// `Completion` after the completer is made.
    fn run(&mut self) -> Completion {
        if let Some(ident) = containing_ident(self) {
            set_surrounding(self, ident);
        }
        self.inference = expected_candidate(self);
        collect(self);
        deep_search(self);
        add_statement_candidates(self);
        sort_items(&mut self.items);
        let items = std::mem::take(&mut self.items);
        Completion::Listed(items, surrounding(self).clone())
    }
}

/// Sorts items by score, the best first, then by label: gopls's
/// `sortItems`.
fn sort_items(items: &mut [Item]) {
    items.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.label.cmp(&b.label))
    });
}
