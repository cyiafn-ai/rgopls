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
use gosyntax::ast::{CaseClause, Comment, CommentGroup, Expr, Ident, ImportSpec, Node, StmtId};
use gosyntax::token::is_exported;
use gotypes::{ObjId, ObjKind};

use super::super::File;
use super::super::find::inspect;
use super::super::goimports::{
    assumed_name, first_error, group, import_decls, import_spec, path_of, prefix_end, spec_pos,
};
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
        return first_error(&whole).ok_or(UNBUILT);
    }
    let decls = full(&[&b"package main;"[..], text].concat());
    let Some(error) = decls.errors.first() else {
        return Err(UNBUILT);
    };
    if !error.message.contains("expected declaration") {
        return first_error(&decls).ok_or(UNBUILT);
    }
    first_error(&full(&[&b"package p; func _() {"[..], text, b"}"].concat())).ok_or(UNBUILT)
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

/// Whether a comment of the file is a `//go:embed` directive, which
/// can make goimports add an import.
fn embeds(file: &File) -> bool {
    let (tree, src) = (file.tree(), file.src());
    tree.all::<Comment>()
        .iter()
        .any(|comment| comment.text(src).starts_with(b"//go:embed"))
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

/// Whether gofmt leaves the part of the file up to its imports as it
/// is, so goimports' printing of it does too.
fn formatted(file: &File) -> bool {
    let src = file.src();
    let end = prefix_end(file.tree(), src);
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
