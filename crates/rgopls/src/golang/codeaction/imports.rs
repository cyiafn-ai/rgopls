//! gopls's `sourceOrganizeImports` where it offers nothing: a file
//! whose imports goimports would leave as they are.
//!
//! gopls runs goimports' `FixImports` on the file, then formats the
//! part of the file up to its imports as goimports does, and offers
//! "Organize Imports" when that changes the text. This decides that
//! nothing changes where its first pass would be done with no fix
//! (every import used, every name a selection reads that the file does
//! not declare is an import) and the imports are already in
//! goimports' order and in gofmt's form. Everything else is refused.

use std::collections::HashSet;

use gocheck::Declared;
use gosyntax::ast::{
    CaseClause, Comment, CommentGroup, Decl, DeclId, Expr, GenDecl, Id, Ident, ImportSpec, Node,
    Pos, Spec, SpecId, StmtId, Tree,
};
use gosyntax::literal::unquote_bytes;
use gosyntax::parser::Parsed;
use gosyntax::scanner::adjusted;
use gosyntax::token::{Token, is_exported};
use gotypes::{ObjId, ObjKind};

use super::super::File;
use super::super::find::inspect;
use super::super::mend::full;
use super::super::objects::object_of;
use super::{Action, Ask, Typed, Unbuilt};

/// What a file whose imports goimports would change is refused with.
const UNBUILT: Unbuilt = Unbuilt("import fixes and the order of imports");

/// Nothing, for a file whose imports goimports leaves as they are.
///
/// # Errors
///
/// [`Unbuilt`] for any other file.
pub(super) fn organize(ask: &Ask<'_>) -> Result<Vec<Action>, Unbuilt> {
    let file = ask.file;
    if !file.errors().is_empty() {
        // goimports cannot parse the file: gopls logs why and offers
        // nothing.
        return unparsed(file).map(|_| Vec::new());
    }
    let plain =
        file.errors().is_empty() && file.src() == file.given() && !file.src().contains(&b'\r');
    let Some(typed) = ask.typed.filter(|_| plain && ask.session.local.is_empty()) else {
        return Err(UNBUILT);
    };
    let settled =
        in_order(file) && !embeds(file) && references_agree(file, typed) && formatted(file);
    if settled {
        Ok(Vec::new())
    } else {
        Err(UNBUILT)
    }
}

/// Why goimports cannot parse `file` as gopls repaired it: Go's
/// `scanner.ErrorList` text of the first error, without the file name.
///
/// goimports parses with all errors, and a text without a package
/// clause as declarations after `package main;`, or else as the
/// statements of a function.
///
/// # Errors
///
/// [`Unbuilt`] where goimports would parse the text as a part of a
/// file, or a line directive moves the error.
pub fn unparsed(file: &File) -> Result<String, Unbuilt> {
    // gopls hands goimports the text after its repair.
    let text = file.src();
    let whole = full(text);
    let Some(first) = whole.errors.first() else {
        return Err(UNBUILT);
    };
    if !first.message.contains("expected 'package'") {
        return first_error(&whole);
    }
    let decls = full(&[&b"package main;"[..], text].concat());
    let Some(error) = decls.errors.first() else {
        return Err(UNBUILT);
    };
    if !error.message.contains("expected declaration") {
        return first_error(&decls);
    }
    first_error(&full(&[&b"package p; func _() {"[..], text, b"}"].concat()))
}

/// Go's text of the first error of `parsed`, at its line and column,
/// and how many follow.
fn first_error(parsed: &Parsed) -> Result<String, Unbuilt> {
    let Some((first, more)) = parsed.errors.split_first() else {
        return Err(UNBUILT);
    };
    if !parsed.directives.is_empty() {
        return Err(UNBUILT);
    }
    let at = adjusted(&parsed.lines, &[], first.pos);
    let mut shown = format!("{}:{}: {}", at.line, at.column, first.message);
    if !more.is_empty() {
        shown = format!("{shown} (and {} more errors)", more.len());
    }
    Ok(shown)
}

/// The import declarations at the start of a file, and the first
/// declaration after them.
type Imports = (Vec<Id<GenDecl>>, Option<DeclId>);

/// The import declarations at the start of the file, and the first
/// declaration after them.
fn import_decls(tree: &Tree) -> Imports {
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
const fn import_spec(spec: SpecId) -> Option<Id<ImportSpec>> {
    match spec.kind() {
        Spec::Import(spec) => Some(spec),
        Spec::Value(_) | Spec::Type(_) => None,
    }
}

/// The path of an import as goimports reads it, or nothing where it
/// does not unquote.
fn path_of(tree: &Tree, src: &[u8], spec: &ImportSpec) -> Vec<u8> {
    let value = tree.get(spec.path).value(src);
    unquote_bytes(&value).map_or_else(|_| Vec::new(), std::borrow::Cow::into_owned)
}

/// The group goimports puts an import in, without the setting `local`:
/// `importGroup`.
fn group(path: &[u8]) -> u8 {
    let first = path.split(|&byte| byte == b'/').next().unwrap_or_default();
    if path.starts_with(b"appengine") {
        2
    } else {
        u8::from(first.contains(&b'.'))
    }
}

/// Whether goimports' `mergeImports` and `sortImports` leave the
/// imports alone and `addImportSpaces` adds no line: one declaration at
/// most, its runs of specs sorted, of one group each and without a
/// twin, and no comment in it but at the end of a spec's line.
fn in_order(file: &File) -> bool {
    let (tree, src) = (file.tree(), file.src());
    let (decls, _) = import_decls(tree);
    let [decl] = decls[..] else {
        return decls.is_empty();
    };
    let decl = tree.get(decl);
    if !decl.lparen.is_valid() {
        return true;
    }
    let specs: Vec<ImportSpec> = tree
        .list(decl.specs)
        .iter()
        .filter_map(|&spec| import_spec(spec))
        .map(|spec| tree.get(spec))
        .collect();
    let Some(last) = specs.last() else {
        return false;
    };
    if file.line(decl.rparen) > file.line(spec_pos(tree, last)) + 1 {
        return false;
    }
    let trailing: HashSet<_> = specs.iter().filter_map(|spec| spec.comment).collect();
    let comments = tree.ids::<CommentGroup>().filter(|&group| {
        let at = tree.pos(group);
        decl.lparen < at && at < decl.rparen && !trailing.contains(&group)
    });
    if comments.count() > 0 {
        return false;
    }
    specs.windows(2).all(|pair| {
        let [before, after] = pair else {
            return true;
        };
        if file.line(spec_pos(tree, after)) > file.line(tree.get(before.path).end) + 1 {
            return true;
        }
        let key = |spec: &ImportSpec| {
            let path = path_of(tree, src, spec);
            let name = spec
                .name
                .map_or_else(Vec::new, |name| tree.get(name).name(src).to_vec());
            (group(&path), path, name)
        };
        let (before, after) = (key(before), key(after));
        before.0 == after.0 && before < after
    })
}

/// Where an import spec starts: at its name, if it has one.
fn spec_pos(tree: &Tree, spec: &ImportSpec) -> Pos {
    spec.name
        .map_or_else(|| tree.get(spec.path).pos, |name| tree.get(name).pos)
}

/// Whether a comment of the file is a `//go:embed` directive, which
/// can make goimports add an import.
fn embeds(file: &File) -> bool {
    let (tree, src) = (file.tree(), file.src());
    tree.all::<Comment>()
        .iter()
        .any(|comment| comment.text(src).starts_with(b"//go:embed"))
}

/// goimports' `ImportPathToAssumedName`: the name a package of `path`
/// likely has.
fn assumed_name(path: &[u8]) -> Vec<u8> {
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

/// The objects the file declares, which Go's parser resolves names to.
fn declared_here(file: &File, typed: Typed<'_>) -> HashSet<ObjId> {
    let (tree, info) = (file.tree(), typed.info);
    let defined = tree
        .ids::<Ident>()
        .filter_map(|id| info.def(id).and_then(Declared::object));
    let clauses = tree
        .ids::<CaseClause>()
        .filter_map(|id| info.clause_var(StmtId::from(id)));
    defined.chain(clauses).collect()
}

/// Whether goimports' first pass finds every import used and no name
/// missing: each name that a selection of an exported name reads and
/// that the file does not declare is the name of an import, and the
/// other way round.
fn references_agree(file: &File, typed: Typed<'_>) -> bool {
    let (tree, src) = (file.tree(), file.src());
    let declared = declared_here(file, typed);
    let mut refs: HashSet<Vec<u8>> = HashSet::new();
    let mut agree = true;
    inspect(tree, Node::File, |node| {
        let Node::Expr(x) = node else {
            return agree;
        };
        let Expr::Selector(selector) = x.kind() else {
            return agree;
        };
        let selector = tree.get(selector);
        let Expr::Ident(left) = selector.x.kind() else {
            return agree;
        };
        let sel = String::from_utf8_lossy(tree.get(selector.sel).name(src));
        if !is_exported(&sel) {
            return agree;
        }
        let object = object_of(typed.info, left);
        let kind = object
            .and_then(|object| typed.store.objects.get(object))
            .map(|object| object.kind);
        match (object, kind) {
            (_, Some(ObjKind::PkgName { .. })) => {
                refs.insert(tree.get(left).name(src).to_vec());
            }
            (Some(object), _) if declared.contains(&object) => {}
            _ => agree = false,
        }
        agree
    });
    let names: HashSet<Vec<u8>> = tree
        .all::<ImportSpec>()
        .iter()
        .filter_map(|spec| {
            let name = spec.name.map(|name| tree.get(name).name(src).to_vec());
            let written = tree.get(spec.path).value(src);
            let skipped = *written == *b"\"C\"" || matches!(name.as_deref(), Some(b"_" | b"."));
            let path: Vec<u8> = written
                .iter()
                .copied()
                .filter(|&byte| byte != b'"')
                .collect();
            (!skipped).then(|| {
                name.filter(|name| !name.is_empty())
                    .unwrap_or_else(|| assumed_name(&path))
            })
        })
        .collect();
    agree && refs == names
}

/// Where goimports' `importPrefix` ends the part of the file it
/// formats: after the imports, or the package clause, and every
/// comment before the first other declaration, at the end of a line.
fn prefix_end(file: &File) -> usize {
    let (tree, src) = (file.tree(), file.src());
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
    for comment in tree.all::<Comment>() {
        if stop.is_some_and(|stop| comment.slash >= stop) {
            break;
        }
        if comment.end.offset() > end {
            end = line_end(comment.end.offset(), true);
        }
    }
    end.min(src.len())
}

/// Whether gofmt leaves the part of the file up to its imports as it
/// is, so goimports' printing of it does too.
fn formatted(file: &File) -> bool {
    let src = file.src();
    let end = prefix_end(file);
    let left = src.get(..end).unwrap_or_default();
    if !left.contains(&b'\n') {
        return false;
    }
    let Ok(printed) = gofmt::source(src) else {
        return false;
    };
    let whole = left.ends_with(b"\n") || printed.get(end) == Some(&b'\n');
    whole && printed.starts_with(left)
}
