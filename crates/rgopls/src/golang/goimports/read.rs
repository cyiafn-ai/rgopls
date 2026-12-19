//! Where the imports are in the part of a file goimports formats, and
//! whether they have a shape the edits are built for.

use gosyntax::ast::{GenDecl, ImportSpec, Node, Tree};
use gosyntax::literal::quote;

use super::{group, import_decls, import_spec, spec_pos};

/// A line's place in x/tools' `byImportSpec` order: group, path,
/// name and comment.
pub(super) type Key<'a> = (u8, &'a [u8], &'a [u8], &'a str);

/// One import spec on a line of its own: what goimports sorts it by,
/// and its text with the comment at the end of its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub group: u8,
    pub path: Vec<u8>,
    pub name: Vec<u8>,
    /// Go's `CommentGroup.Text` of the comment at the end of the line.
    pub comment: Option<String>,
    pub text: Vec<u8>,
    /// How much of `text` is the spec, without its comment.
    pub code: usize,
}

impl Line {
    /// The spec that imports `path` under `name`, which may be empty.
    pub fn new(name: &str, path: &str) -> Self {
        let mut text = quote(path).into_bytes();
        if !name.is_empty() {
            text = [name.as_bytes(), b" ", &text].concat();
        }
        Self {
            group: group(path.as_bytes()),
            path: path.as_bytes().to_vec(),
            name: name.as_bytes().to_vec(),
            comment: None,
            code: text.len(),
            text,
        }
    }

    /// x/tools' `byImportSpec` order.
    pub fn key(&self) -> Key<'_> {
        (
            self.group,
            &self.path,
            &self.name,
            self.comment.as_deref().unwrap_or_default(),
        )
    }

    /// Whether this spec imports what `other` does, under its name.
    pub fn same(&self, other: &Self) -> bool {
        self.path == other.path && self.name == other.name
    }
}

/// A spec of an import declaration, the line its `Pos` is on, counted
/// from 0, and the line its `End` is on once merged into the first
/// declaration: Go moves its path to the first's keyword and keeps its
/// length.
#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub line: Line,
    pub row: usize,
    pub literal: usize,
    pub merged_end: usize,
}

/// An import declaration: the line of its keyword and its specs.
#[derive(Clone, Debug)]
pub(super) struct Decl {
    pub row: usize,
    pub specs: Vec<Spec>,
}

/// The import declarations of a file, which go from the start of the
/// line of the first to `end`. `parens` says whether the first has
/// parentheses.
#[derive(Clone, Debug)]
pub(super) struct Declared {
    pub start: usize,
    pub end: usize,
    pub parens: bool,
    pub decls: Vec<Decl>,
}

/// Where the imports of a file are, in the part of it that goimports
/// formats.
#[derive(Clone, Debug)]
pub(super) enum Shape {
    /// A new import declaration goes at `at`, between `open` and
    /// `close`. After `import "C"` (`cgo`) the file already imports
    /// that.
    Bare {
        at: usize,
        open: &'static [u8],
        close: &'static [u8],
        cgo: bool,
    },
    /// The comment at the end of the package clause's line, from `at`,
    /// goes after a new import declaration: nothing follows it in the
    /// file.
    Moved { name_end: usize, at: usize },
    /// The import declarations.
    Declared(Declared),
}

/// The start and the end of the line `offset` is on, without its
/// newline.
fn line_of(src: &[u8], offset: usize) -> (usize, usize) {
    let before = src.get(..offset).unwrap_or_default();
    let start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |at| at + 1);
    let after = src.get(offset..).unwrap_or_default();
    let end = after
        .iter()
        .position(|&b| b == b'\n')
        .map_or(src.len(), |at| offset + at);
    (start, end)
}

/// The line `offset` is on, counted from 0.
fn row(src: &[u8], offset: usize) -> usize {
    let before = src.get(..offset).unwrap_or_default();
    before.iter().map(|&b| usize::from(b == b'\n')).sum()
}

/// Whether `text` is nothing but spaces and tabs.
fn blank(text: &[u8]) -> bool {
    text.iter().all(|&b| b == b' ' || b == b'\t')
}

/// The rest of a line holds more than blanks and a `//` comment.
struct NotComment;

/// Go's `CommentGroup.Text` of a `//` comment alone on the rest of a
/// line, nothing for a rest of blanks, and [`NotComment`] where
/// `rest` holds something else.
fn line_comment(rest: &[u8]) -> Result<Option<String>, NotComment> {
    let rest = rest.trim_ascii();
    if rest.is_empty() {
        return Ok(None);
    }
    let text = rest.strip_prefix(b"//").ok_or(NotComment)?;
    let text = text.strip_prefix(b" ").unwrap_or(text).trim_ascii_end();
    let text = String::from_utf8_lossy(text);
    Ok(Some(if text.is_empty() {
        String::new()
    } else {
        format!("{text}\n")
    }))
}

/// Where the imports of `left`, the part of `src` goimports formats,
/// are, where they have a shape the edits are built for.
pub(super) fn shape(tree: &Tree, left: &[u8], src: &[u8]) -> Option<Shape> {
    let decls: Vec<GenDecl> = import_decls(tree)
        .0
        .iter()
        .map(|&decl| tree.get(decl))
        .collect();
    match decls.as_slice() {
        [] => bare(tree, left, src),
        [decl] => after_cgo(tree, left, decl).or_else(|| {
            let (start, end, decl) = declared(tree, left, decl)?;
            if decl.specs.iter().any(|spec| spec.line.path == b"C") {
                return None;
            }
            Some(Shape::Declared(Declared {
                start,
                end,
                parens: decls.first()?.lparen.is_valid(),
                decls: vec![decl],
            }))
        }),
        [first, ..] => merged(tree, left, &decls).map(|(start, end, mut decls)| {
            let keyword = first.tok_pos.offset();
            for spec in decls.iter_mut().skip(1).flat_map(|decl| &mut decl.specs) {
                spec.merged_end = row(left, keyword + spec.literal);
            }
            Shape::Declared(Declared {
                start,
                end,
                parens: first.lparen.is_valid(),
                decls,
            })
        }),
    }
}

/// Several import declarations, which goimports merges into the first:
/// each as [`declared`] reads it, nothing but blank lines between and
/// after them, and no comment in them.
fn merged(tree: &Tree, left: &[u8], decls: &[GenDecl]) -> Option<Spanned<Vec<Decl>>> {
    let mut read = Vec::with_capacity(decls.len());
    let (mut start, mut end) = (None, 0);
    for decl in decls {
        let (from, to, decl) = declared(tree, left, decl)?;
        let commented = decl.specs.iter().any(|spec| spec.line.comment.is_some());
        let cgo = decl.specs.iter().any(|spec| spec.line.path == b"C");
        let apart = start.is_some() && !left.get(end..from)?.trim_ascii().is_empty();
        if commented || cgo || apart {
            return None;
        }
        start.get_or_insert(from);
        end = to;
        read.push(decl);
    }
    if !left.get(end..)?.trim_ascii().is_empty() {
        return None;
    }
    Some((start?, end, read))
}

/// Where a new import declaration goes in `src`, a file without one:
/// after the package clause, which must end its line or have a `//`
/// comment after it. `AddNamedImport` puts it two bytes after such a
/// comment, which may be the line after the next one, the next one,
/// which takes the blank line away, or past the end of the file, which
/// puts the comment after the import.
fn bare(tree: &Tree, left: &[u8], src: &[u8]) -> Option<Shape> {
    let file = tree.file();
    let name = tree.end(Node::Expr(file.name?.into())).offset();
    let (start, end) = line_of(left, name);
    if file.package_pos.offset() < start {
        return None;
    }
    let at = (end + 1).min(left.len());
    let lead = |at| Shape::Bare {
        at,
        open: b"\nimport ",
        close: b"\n",
        cgo: false,
    };
    if line_comment(left.get(name..end)?).ok()?.is_none() {
        return Some(lead(at));
    }
    if end + 2 > src.len() {
        let slash = name + left.get(name..end)?.iter().position(|&b| b == b'/')?;
        return Some(Shape::Moved {
            name_end: name,
            at: slash,
        });
    }
    if src.get(at).is_none_or(|&next| next == b'\n') {
        if left.get(end + 2).is_some_and(|&first| first != b'\n') {
            // The declaration goes on the line of the comment there.
            return Some(Shape::Bare {
                at: end + 2,
                open: b"import ",
                close: b" ",
                cgo: false,
            });
        }
        return Some(lead(at));
    }
    // The declaration goes on the next line, without a blank line.
    (at >= left.len()).then_some(Shape::Bare {
        at,
        open: b"import ",
        close: b"\n",
        cgo: false,
    })
}

/// Where a new import declaration goes after `decl`, an `import "C"`
/// that `AddNamedImport` leaves alone: on the next line, since the new
/// declaration starts where that one ends.
fn after_cgo(tree: &Tree, left: &[u8], decl: &GenDecl) -> Option<Shape> {
    let [spec] = tree.list(decl.specs) else {
        return None;
    };
    let spec = tree.get(import_spec(*spec)?);
    let path = tree.get(spec.path);
    let end = path.end.offset();
    let cgo = left.get(path.pos.offset()..end)? == b"\"C\"";
    if decl.lparen.is_valid() || spec.name.is_some() || !cgo {
        return None;
    }
    let (_, line_end) = line_of(left, end);
    if !blank(left.get(end..line_end)?) {
        return None;
    }
    Some(Shape::Bare {
        at: (line_end + 1).min(left.len()),
        open: b"import ",
        close: b"\n",
        cgo: true,
    })
}

/// What is read from `start` to `end` of a text.
type Spanned<T> = (usize, usize, T);

/// The import declaration `decl` of `left`, from the start of its line
/// to its end, where it starts its line, each spec is on a line of its
/// own and nothing else is in it but blank lines.
fn declared(tree: &Tree, left: &[u8], decl: &GenDecl) -> Option<Spanned<Decl>> {
    let tok = decl.tok_pos.offset();
    let (start, line_end) = line_of(left, tok);
    if !blank(left.get(start..tok)?) {
        return None;
    }
    let parens = decl.lparen.is_valid();
    let mut read = Decl {
        row: row(left, tok),
        specs: Vec::new(),
    };
    let (inner, end) = if parens {
        let (lparen, rparen) = (decl.lparen.offset(), decl.rparen.offset());
        if lparen >= line_end || !blank(left.get(lparen + 1..line_end)?) {
            let empty = tree.list(decl.specs).is_empty() && rparen < line_end;
            return (lparen < line_end && empty).then_some((start, rparen + 1, read));
        }
        let (close_start, close_end) = line_of(left, rparen);
        if !blank(left.get(close_start..rparen)?) {
            return None;
        }
        line_comment(left.get(rparen + 1..close_end)?).ok()?;
        ((line_end + 1, close_start), rparen + 1)
    } else {
        ((line_end, line_end), line_end)
    };
    for &spec in tree.list(decl.specs) {
        let spec = spec_line(
            tree,
            left,
            &tree.get(import_spec(spec)?),
            parens.then_some(inner),
        )?;
        if read.specs.last().is_some_and(|last| last.row == spec.row) {
            return None;
        }
        read.specs.push(spec);
    }
    if parens {
        let between = left.get(inner.0..inner.1)?;
        let lines = between.split(|&b| b == b'\n');
        if lines.filter(|line| !blank(line)).count() != read.specs.len() {
            return None;
        }
    }
    Some((start, end, read))
}

/// The import spec `spec` of `left` as a line of its own, between the
/// offsets `inner` of a declaration in parentheses: only blanks before
/// it there, a simple quoted path, and only a `//` comment after it.
fn spec_line(
    tree: &Tree,
    left: &[u8],
    spec: &ImportSpec,
    inner: Option<(usize, usize)>,
) -> Option<Spec> {
    let at = spec_pos(tree, spec).offset();
    let path = tree.get(spec.path);
    let (from, to) = line_of(left, at);
    let raw = left.get(path.pos.offset()..path.end.offset())?;
    let quoted = raw.strip_prefix(b"\"")?.strip_suffix(b"\"")?;
    let inside = inner.is_none_or(|(first, last)| from >= first && to <= last);
    let simple = path.end.offset() <= to && !quoted.contains(&b'\\');
    if !inside || !simple || (inner.is_some() && !blank(left.get(from..at)?)) {
        return None;
    }
    let comment = line_comment(left.get(path.end.offset()..to)?).ok()?;
    let line = row(left, from);
    let name = spec
        .name
        .map_or_else(Vec::new, |name| tree.get(name).name(left).to_vec());
    Some(Spec {
        line: Line {
            group: group(quoted),
            path: quoted.to_vec(),
            name,
            comment,
            code: path.end.offset() - at,
            text: left.get(at..to)?.trim_ascii_end().to_vec(),
        },
        row: line,
        literal: path.end.offset() - path.pos.offset(),
        merged_end: line,
    })
}
