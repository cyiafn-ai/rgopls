//! The semantic tokens of a Go file: gopls's `golang.SemanticTokens`
//! after it has the package, and `semtok.Encode`.

mod comments;
mod idents;
mod nodes;

use std::collections::HashMap;

use gocheck::FileInfo;
use gosyntax::ast::{Decl, Node, Pos, Spec, Tree, children};
use gotypes::{ObjId, ObjKind, PkgId, Store};

use super::File;

/// What a token is: gopls's `semtok.Type`, in the order of its
/// `semtok.Types`, which is the legend the server announces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An imported package name.
    Namespace,
    /// A type name.
    Type,
    /// A type parameter.
    TypeParameter,
    /// A parameter variable.
    Parameter,
    /// A field of a struct.
    Property,
    /// A variable or a constant.
    Variable,
    /// A function.
    Function,
    /// A method.
    Method,
    /// A token of a template.
    Macro,
    /// A keyword.
    Keyword,
    /// A comment.
    Comment,
    /// A string literal.
    String,
    /// A number literal.
    Number,
    /// An operator.
    Operator,
    /// A label.
    Label,
}

impl Kind {
    /// The place of the kind in the legend, from 0.
    #[must_use]
    pub const fn index(self) -> u32 {
        match self {
            Self::Namespace => 0,
            Self::Type => 1,
            Self::TypeParameter => 2,
            Self::Parameter => 3,
            Self::Property => 4,
            Self::Variable => 5,
            Self::Function => 6,
            Self::Method => 7,
            Self::Macro => 8,
            Self::Keyword => 9,
            Self::Comment => 10,
            Self::String => 11,
            Self::Number => 12,
            Self::Operator => 13,
            Self::Label => 14,
        }
    }
}

/// The modifiers of a token as bits: bit `i` is the modifier at `i`
/// in gopls's `semtok.Modifiers`, the legend the server announces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods(pub u32);

impl Mods {
    /// No modifier.
    pub const NONE: Self = Self(0);
    /// The name that declares a symbol.
    pub const DEFINITION: Self = Self(1);
    /// A constant.
    pub const READONLY: Self = Self(1 << 1);
    /// A predeclared symbol.
    pub const DEFAULT_LIBRARY: Self = Self(1 << 2);
    /// A variable of a package.
    pub const STATIC: Self = Self(1 << 3);
    /// Of an array type.
    pub const ARRAY: Self = Self(1 << 4);
    /// Of a boolean type.
    pub const BOOL: Self = Self(1 << 5);
    /// Of a channel type.
    pub const CHAN: Self = Self(1 << 6);
    /// A directive of a format string.
    pub const FORMAT: Self = Self(1 << 7);
    /// Of an interface type.
    pub const INTERFACE: Self = Self(1 << 8);
    /// Of a map type.
    pub const MAP: Self = Self(1 << 9);
    /// Of a numeric type.
    pub const NUMBER: Self = Self(1 << 10);
    /// Of a pointer type.
    pub const POINTER: Self = Self(1 << 11);
    /// Of a function type.
    pub const SIGNATURE: Self = Self(1 << 12);
    /// Of a slice type.
    pub const SLICE: Self = Self(1 << 13);
    /// Of a string type.
    pub const STRING: Self = Self(1 << 14);
    /// Of a struct type.
    pub const STRUCT: Self = Self(1 << 15);
    /// A definition that hides another of an outer scope.
    pub const SHADOWING: Self = Self(1 << 16);

    /// These modifiers and those of `other`.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// One token: gopls's `semtok.Token`. Places are as an editor names
/// them, in UTF-16 units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// The line, from 0.
    pub line: u32,
    /// The column it starts at.
    pub start: u32,
    /// How long it is, on its line.
    pub len: u32,
    /// What it is.
    pub kind: Kind,
    /// Its modifiers.
    pub mods: Mods,
}

/// The tokens `tokens` as the protocol encodes them: gopls's
/// `semtok.Encode`.
///
/// Five numbers a token, for an editor that takes the kinds whose bits
/// `kinds` sets, by [`Kind::index`], and the modifiers that `mods`
/// sets. The tokens are sorted by place first, as Go's unstable sort
/// leaves two at one place.
#[must_use]
pub fn encode(tokens: &mut Vec<Token>, kinds: u32, mods: u32) -> Vec<u32> {
    gosort::sort_by_key(tokens, |token| (token.line, token.start));
    let mut code = Vec::with_capacity(tokens.len() * 5);
    let (mut line, mut start) = (0, 0);
    for token in tokens.iter() {
        let kind = token.kind.index();
        if kinds & (1 << kind) == 0 {
            continue;
        }
        let delta_line = token.line.wrapping_sub(line);
        let delta_start = if delta_line > 0 {
            token.start
        } else {
            token.start.wrapping_sub(start)
        };
        let fields = [
            delta_line,
            delta_start,
            token.len,
            kind,
            token.mods.0 & mods,
        ];
        code.extend_from_slice(&fields);
        (line, start) = (token.line, token.start);
    }
    code
}

/// The package names that the imports of a package declare, and the
/// name of the package of each import path.
///
/// gopls's `importByName`, with none for a name that files import
/// different packages as, and what its `importSpec` reads of the
/// metadata.
#[derive(Clone, Debug, Default)]
pub struct Imports {
    /// The package names by their names.
    pub by_name: HashMap<String, Option<ObjId>>,
    /// The name of the package each import path stands for.
    pub names: HashMap<String, String>,
}

impl Imports {
    /// Notes the package names that the imports of the file `tree`
    /// declare, which `info` says, in the order of the imports.
    pub fn note(&mut self, tree: &Tree, info: &FileInfo, store: &Store) {
        let decls = tree.list(tree.file().decls);
        let gens = decls.iter().filter_map(|decl| match decl.kind() {
            Decl::Gen(decl) => Some(tree.get(decl)),
            Decl::Bad(_) | Decl::Func(_) => None,
        });
        let specs = gens.flat_map(|decl| tree.list(decl.specs).iter());
        for spec in specs {
            let Spec::Import(spec) = spec.kind() else {
                continue;
            };
            let Some(obj) = info.import(spec) else {
                continue;
            };
            let Some(object) = store.objects.get(obj) else {
                continue;
            };
            let ObjKind::PkgName { imported } = object.kind else {
                continue;
            };
            let name = store.names.get(object.name).to_owned();
            keep(&mut self.by_name, store, name, obj, imported);
        }
    }
}

/// Keeps the package name `obj`, which imports `imported`, under
/// `name` in `by_name`, or none there if a name kept before imports
/// another package.
fn keep(
    by_name: &mut HashMap<String, Option<ObjId>>,
    store: &Store,
    name: String,
    obj: ObjId,
    imported: PkgId,
) {
    match by_name.get_mut(&name) {
        Some(kept) => {
            if kept.is_some_and(|earlier| imported_of(store, earlier) != Some(imported)) {
                *kept = None;
            }
        }
        None => {
            by_name.insert(name, Some(obj));
        }
    }
}

/// The package that the package name `obj` stands for.
fn imported_of(store: &Store, obj: ObjId) -> Option<PkgId> {
    if let ObjKind::PkgName { imported } = store.objects.get(obj)?.kind {
        Some(imported)
    } else {
        None
    }
}

/// What the checker found in the file and its package.
#[derive(Clone, Copy, Debug)]
pub struct Typed<'a> {
    /// What the checker found in the file.
    pub info: &'a FileInfo,
    /// The types and objects.
    pub store: &'a Store,
    /// The package of the file.
    pub pkg: PkgId,
    /// How far the positions of the file are in the store's row.
    pub shift: u32,
}

/// The walk over a file that finds its tokens: gopls's
/// `tokenVisitor`.
struct Scan<'a> {
    /// The file.
    file: &'a File,
    /// Its types.
    typed: Typed<'a>,
    /// The imports of its package.
    imports: &'a Imports,
    /// Where the part asked for starts.
    start: Pos,
    /// Where it ends.
    end: Pos,
    /// The nodes from the declaration down to the one looked at.
    stack: Vec<Node>,
    /// The tokens found.
    tokens: Vec<Token>,
}

/// The tokens of the part from `start` to `end` of `file`, unsorted:
/// what gopls's `tokenVisitor.visit` finds.
#[must_use]
pub fn tokens(file: &File, typed: Typed<'_>, imports: &Imports, part: (Pos, Pos)) -> Vec<Token> {
    let mut scan = Scan {
        file,
        typed,
        imports,
        start: part.0,
        end: part.1,
        stack: Vec::new(),
        tokens: Vec::new(),
    };
    scan.visit();
    scan.tokens
}

impl<'a> Scan<'a> {
    /// The tree of the file.
    const fn tree(&self) -> &'a Tree {
        self.file.tree()
    }

    /// Finds the tokens of the package clause, of the declarations
    /// and of the comments in the part.
    fn visit(&mut self) {
        let tree = self.tree();
        let header = tree.file();
        self.token(
            header.package_pos,
            "package".len(),
            Kind::Keyword,
            Mods::NONE,
        );
        if let Some(name) = header.name {
            let name = tree.get(name);
            let len = name.name(self.file.src()).len();
            self.token(name.pos, len, Kind::Namespace, Mods::NONE);
        }
        let decls = tree.list(header.decls).to_vec();
        for decl in decls {
            let node = Node::Decl(decl);
            if self.tree().end(node) <= self.start || self.tree().pos(node) >= self.end {
                continue;
            }
            self.inspect(node);
        }
        comments::comments(self);
    }

    /// Looks at `root` and the nodes below it, a node before those it
    /// holds, with the nodes above each on the stack: Go's
    /// `ast.Inspect` with gopls's `tokenVisitor.inspect`.
    fn inspect(&mut self, root: Node) {
        let mut ahead = vec![(root, 0)];
        let mut listed = Vec::new();
        while let Some((node, depth)) = ahead.pop() {
            self.stack.truncate(depth);
            self.stack.push(node);
            if !nodes::node(self, node) {
                continue;
            }
            listed.clear();
            children(self.tree(), node, &mut listed);
            ahead.extend(listed.iter().rev().map(|&child| (child, depth + 1)));
        }
        self.stack.clear();
    }

    /// Notes a token of `len` bytes at `start`, where it is in the part
    /// and on one line: gopls's `tokenVisitor.token`.
    fn token(&mut self, start: Pos, len: usize, kind: Kind, mods: Mods) {
        let Ok(bytes) = u32::try_from(len) else {
            return;
        };
        if !start.is_valid() || bytes == 0 {
            return;
        }
        let end = start.plus(bytes);
        if start >= self.end || end <= self.start {
            return;
        }
        let Some(range) = self.file.range(start, end) else {
            return;
        };
        if range.end.line != range.start.line {
            return;
        }
        self.tokens.push(Token {
            line: range.start.line,
            start: range.start.character,
            len: range.end.character.saturating_sub(range.start.character),
            kind,
            mods,
        });
    }

    /// The tokens of a text from `start` to `end` over several lines,
    /// one for each line without its line end: gopls's
    /// `tokenVisitor.multiline`.
    fn multiline(&mut self, start: Pos, end: Pos, kind: Kind) {
        let (first, last) = (self.file.line(start), self.file.line(end));
        let size = self.file.src().len();
        let length = |line: usize| {
            let from = self.file.line_start(line).map_or(0, Pos::offset);
            let next = self.file.line_start(line + 1).map_or(size, Pos::offset);
            next.saturating_sub(from)
        };
        let line_start = |line: usize| self.file.line_start(line).unwrap_or(Pos::NONE);
        let column = start.offset() - line_start(first).offset();
        let first_len = length(first).saturating_sub(column + 1);
        let middle: Vec<(Pos, usize)> = (first + 1..last)
            .map(|line| (line_start(line), length(line).saturating_sub(1)))
            .collect();
        let last_len = end.offset().saturating_sub(line_start(last).offset());
        self.token(start, first_len, kind, Mods::NONE);
        for (at, len) in middle {
            self.token(at, len, kind, Mods::NONE);
        }
        self.token(line_start(last), last_len, kind, Mods::NONE);
    }

    /// Where `keyword` first is in the text from `start` up to `end`,
    /// or no position: gopls's `findKeyword`.
    fn keyword(&self, keyword: &str, start: Pos, end: Pos) -> Pos {
        let text = self.file.src();
        let part = text.get(start.offset()..end.offset()).unwrap_or_default();
        let found = part
            .windows(keyword.len())
            .position(|window| window == keyword.as_bytes());
        found.map_or(Pos::NONE, |at| {
            start.plus(u32::try_from(at).unwrap_or(u32::MAX))
        })
    }
}
