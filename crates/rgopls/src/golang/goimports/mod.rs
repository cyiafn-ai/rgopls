//! goimports' work on the imports of a file as gopls asks for it: the
//! part of the file it formats, the groups it sorts imports into, and
//! the edits that add one import, gopls's `ComputeImportFixEdits`.
//!
//! goimports adds an import to the tree with x/tools'
//! `AddNamedImport`, sorts the runs of specs with `sortImports`, prints
//! the part of the file up to the imports, puts a blank line between
//! two groups of a run (`addImportSpaces`) and formats the result. Here
//! the same is done to the text: the new spec goes on a line of its own
//! after the spec `AddNamedImport` picks, each run is sorted and split
//! by group, and gofmt formats the text. That holds for imports in one
//! declaration, each spec on a line of its own with no comment but one
//! at the end of its line; other shapes are declined by name.

mod block;
mod read;

use gosyntax::ast::{Decl, DeclId, GenDecl, Id, ImportSpec, Node, Pos, Spec, SpecId, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::parser::{Mode, Parsed, parse_file};
use gosyntax::scanner::adjusted;
use gosyntax::token::Token;

use read::{Line, Shape};

/// The import declarations at the start of a file, and the first
/// declaration after them.
pub type Imports = (Vec<Id<GenDecl>>, Option<DeclId>);

/// The import declarations at the start of the file, and the first
/// declaration after them.
#[must_use]
pub fn import_decls(tree: &Tree) -> Imports {
    let mut imports = Vec::new();
    for &decl in tree.list(tree.file().decls) {
        match decl.kind() {
            Decl::Gen(general) if tree.get(general).tok == Token::Import => imports.push(general),
            Decl::Gen(_) | Decl::Func(_) | Decl::Bad(_) => return (imports, Some(decl)),
        }
    }
    (imports, None)
}

/// The import spec `spec` is.
#[must_use]
pub const fn import_spec(spec: SpecId) -> Option<Id<ImportSpec>> {
    match spec.kind() {
        Spec::Import(spec) => Some(spec),
        Spec::Value(_) | Spec::Type(_) => None,
    }
}

/// The path of an import as goimports reads it, or nothing where it
/// does not unquote.
#[must_use]
pub fn path_of(tree: &Tree, src: &[u8], spec: &ImportSpec) -> Vec<u8> {
    let value = tree.get(spec.path).value(src);
    unquote_bytes(&value).map_or_else(|_| Vec::new(), std::borrow::Cow::into_owned)
}

/// The group goimports puts an import in, without the setting `local`:
/// `importGroup`.
#[must_use]
pub fn group(path: &[u8]) -> u8 {
    let first = path.split(|&byte| byte == b'/').next().unwrap_or_default();
    if path.starts_with(b"appengine") {
        2
    } else {
        u8::from(first.contains(&b'.'))
    }
}

/// goimports' `ImportPathToAssumedName`: the name a package of `path`
/// likely has.
#[must_use]
pub fn assumed_name(path: &[u8]) -> Vec<u8> {
    let path = String::from_utf8_lossy(path);
    let base = |path: &str| -> String {
        let trimmed = path.trim_end_matches('/');
        if trimmed.is_empty() {
            return if path.is_empty() {
                ".".to_owned()
            } else {
                "/".to_owned()
            };
        }
        trimmed.rsplit('/').next().unwrap_or(trimmed).to_owned()
    };
    let mut name = base(&path);
    let version = name.strip_prefix('v').is_some_and(is_go_int);
    if version {
        let dir = path.trim_end_matches('/');
        let dir = dir.rsplit_once('/').map_or("", |(dir, _)| dir);
        if !dir.is_empty() {
            name = base(dir);
        }
    }
    let name = name.strip_prefix("go-").unwrap_or(&name);
    let end = name
        .char_indices()
        .find(|&(_, ch)| {
            !(ch == '_'
                || ch.is_ascii_alphanumeric()
                || !ch.is_ascii() && (gounicode::is_letter(ch) || gounicode::is_digit(ch)))
        })
        .map_or(name.len(), |(at, _)| at);
    name.get(..end).unwrap_or_default().as_bytes().to_vec()
}

/// Whether `text` is a number `strconv.Atoi` reads.
fn is_go_int(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    !digits.is_empty() && digits.len() < 19 && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// Where an import spec starts: at its name, if it has one.
#[must_use]
pub fn spec_pos(tree: &Tree, spec: &ImportSpec) -> Pos {
    spec.name
        .map_or_else(|| tree.get(spec.path).pos, |name| tree.get(name).pos)
}

/// Where gopls's `importPrefix` ends the part of the file goimports
/// formats: after the imports, or the package clause, and every
/// comment before the first other declaration, at the end of a line.
#[must_use]
pub fn prefix_end(tree: &Tree, src: &[u8]) -> usize {
    let (decls, first) = import_decls(tree);
    let line_end = |offset: usize, comment: bool| {
        let offset = offset.min(src.len());
        if src.get(offset) == Some(&b'\n') {
            return offset + 1;
        }
        let last_line = !src.get(offset..).unwrap_or_default().contains(&b'\n');
        if last_line && (comment || offset + 1 == src.len()) {
            src.len()
        } else {
            offset
        }
    };
    let ends = decls
        .iter()
        .map(|&decl| tree.end(Node::Decl(decl.into())).offset());
    let mut end = ends.max().unwrap_or_default();
    if end == 0 {
        let name = tree
            .file()
            .name
            .map_or(Pos::NONE, |name| tree.end(Node::Expr(name.into())));
        end = line_end(name.offset(), false);
    }
    let stop = first.map(|decl| tree.pos(Node::Decl(decl)));
    for comment in tree.all::<gosyntax::ast::Comment>() {
        if stop.is_some_and(|stop| comment.slash >= stop) {
            break;
        }
        if comment.end.offset() > end {
            end = line_end(comment.end.offset(), true);
        }
    }
    end.min(src.len())
}

/// Go's text of the first error of `parsed`, at its line and column,
/// and how many follow: the `scanner.ErrorList` of a file without a
/// name. None where there is no error or a line directive moves it.
#[must_use]
pub fn first_error(parsed: &Parsed) -> Option<String> {
    let (first, more) = parsed.errors.split_first()?;
    if !parsed.directives.is_empty() {
        return None;
    }
    let at = adjusted(&parsed.lines, &[], first.pos);
    let mut shown = format!("{}:{}: {}", at.line, at.column, first.message);
    if !more.is_empty() {
        shown = format!("{shown} (and {} more errors)", more.len());
    }
    Some(shown)
}

/// Why the edits that add an import are not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Declined {
    /// The parser fails on the file up to its imports: gopls's
    /// `importPrefix` fails with these words.
    Unparsed(String),
    /// The imports have a shape this does not handle.
    Unbuilt,
}

/// The part of a file goimports formats and where its imports are,
/// read once for any number of imports added to it.
#[derive(Clone, Debug)]
pub struct Prefix {
    left: Vec<u8>,
    shape: Shape,
}

/// The edits that turn the part of the file goimports formats into the
/// same part after an import is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixed {
    /// Offsets in [`Prefix::left`], in order and apart.
    pub edits: Vec<godiff::Edit>,
}

impl Prefix {
    /// Reads the part of `src` goimports formats.
    ///
    /// # Errors
    ///
    /// [`Declined::Unparsed`] where gopls's `importPrefix` fails, and
    /// [`Declined::Unbuilt`] for imports of a shape not handled here.
    pub fn read(src: &[u8]) -> Result<Self, Declined> {
        let parsed = parse_file(src, Mode::IMPORTS_ONLY | Mode::PARSE_COMMENTS);
        if !parsed.errors.is_empty() {
            let error = first_error(&parsed).ok_or(Declined::Unbuilt)?;
            return Err(Declined::Unparsed(format!(
                "importPrefix: failed to parse: {error}"
            )));
        }
        if src.contains(&b'\r') {
            return Err(Declined::Unbuilt);
        }
        let tree = &parsed.tree;
        let end = prefix_end(tree, src);
        let mut left = src.get(..end).unwrap_or_default().to_vec();
        if !left.contains(&b'\n') && end < src.len() {
            // gopls formats the whole file then.
            return Err(Declined::Unbuilt);
        }
        if !left.ends_with(b"\n") {
            left.push(b'\n');
        }
        let shape = read::shape(tree, &left, src).ok_or(Declined::Unbuilt)?;
        Ok(Self { left, shape })
    }

    /// The part of the file goimports formats, with a newline at its
    /// end: what the edits are made to.
    #[must_use]
    pub fn left(&self) -> &[u8] {
        &self.left
    }

    /// The edits that import `path` under `name`, which may be empty.
    ///
    /// # Errors
    ///
    /// [`Declined::Unbuilt`] where the imports merge in a way not
    /// handled here or gofmt fails on the text made.
    pub fn add(&self, name: &str, path: &str) -> Result<Fixed, Declined> {
        let new = Line::new(name, path);
        let text = match &self.shape {
            Shape::Bare { cgo: true, .. } if name.is_empty() && path == "C" => self.left.clone(),
            Shape::Bare {
                at, open, close, ..
            } => {
                let (head, tail) = self.left.split_at(*at);
                [head, open, &new.text, close, tail].concat()
            }
            Shape::Moved { name_end, at } => {
                let head = self.left.get(..*name_end).unwrap_or_default();
                let comment = self.left.get(*at..).unwrap_or_default();
                [head, b"\n\nimport ", &new.text, b"\n\n", comment].concat()
            }
            Shape::Declared(declared) => {
                let block = block::added(declared, new).ok_or(Declined::Unbuilt)?;
                let head = self.left.get(..declared.start).unwrap_or_default();
                let tail = self.left.get(declared.end..).unwrap_or_default();
                block::spaced(&[head, &block.text, tail].concat(), &block.breaks)
            }
        };
        let mut fixed = gofmt::source(&text).ok().ok_or(Declined::Unbuilt)?;
        if !fixed.ends_with(b"\n") {
            fixed.push(b'\n');
        }
        Ok(Fixed {
            edits: godiff::diff(&self.left, &fixed),
        })
    }
}

#[cfg(test)]
mod tests;
