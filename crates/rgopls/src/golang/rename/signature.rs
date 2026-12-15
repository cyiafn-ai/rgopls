//! What gopls offers to rename at the `func` of a declaration: its
//! signature on one line, with a name for each parameter that has
//! none or is blank (`prepareRenameFuncSignature`, `nameBlankParams`).

use std::collections::HashSet;

use gofmt::{Config, Mode, Source, print_bare};
use gosyntax::ast::{Decl, ExprId, FieldList, FuncDecl, Id};

use super::super::File;

/// The text of the signature of `decl` in `file`, on one line.
///
/// It has `_0`, `_1` and so on for its parameters without a name and
/// its blank ones, each number one that no parameter has, printed as
/// Go prints a node without a file set. Each part is printed from the
/// tree, a repaired one too, and the whole is parsed and printed
/// again. Nothing where that text does not parse or a part is too
/// deep to print.
#[must_use]
pub fn placeholder(file: &File, decl: Id<FuncDecl>) -> Option<String> {
    let tree = file.tree();
    let signature = tree.get(tree.get(decl).ty);
    let params = tree.list(tree.get(signature.params).list);
    let src = file.src();
    let taken: HashSet<&[u8]> = params
        .iter()
        .flat_map(|field| tree.list(field.names))
        .map(|&name| tree.get(name).name(src))
        .collect();
    let mut blanks = 0..;
    let mut fresh = || {
        let n = blanks.find(|n| !taken.contains(format!("_{n}").as_bytes()))?;
        Some(format!("_{n}"))
    };
    let mut text = String::from("package p\nfunc _");
    if let Some(tparams) = signature.type_params {
        text.push('[');
        text.push_str(&fields(file, tparams, &mut || None)?);
        text.push(']');
    }
    text.push('(');
    text.push_str(&fields(file, signature.params, &mut fresh)?);
    text.push(')');
    if let Some(results) = signature.results {
        text.push_str(" (");
        text.push_str(&fields(file, results, &mut || None)?);
        text.push(')');
    }
    printed(&File::parse(text.as_bytes()))
}

/// The fields of `list`, each its names and its printed type, with a
/// name from `fresh` in place of `_` and for a field without names
/// where `fresh` gives one.
fn fields<F: FnMut() -> Option<String>>(
    file: &File,
    list: Id<FieldList>,
    fresh: &mut F,
) -> Option<String> {
    let tree = file.tree();
    let mut parts = Vec::new();
    for field in tree.list(tree.get(list).list) {
        let mut names = Vec::new();
        for &id in tree.list(field.names) {
            let name = tree.get(id).name(file.src());
            let blank = if name == b"_" { fresh() } else { None };
            names.push(blank.unwrap_or_else(|| String::from_utf8_lossy(name).into_owned()));
        }
        if names.is_empty()
            && let Some(name) = fresh()
        {
            names.push(name);
        }
        let ty = bare(file, field.ty)?;
        parts.push(if names.is_empty() {
            ty
        } else {
            format!("{} {ty}", names.join(", "))
        });
    }
    Some(parts.join(", "))
}

/// The type of the first declaration of `file`, a function, printed on
/// one line as `printer.Fprint` prints it.
fn printed(file: &File) -> Option<String> {
    let tree = file.tree();
    let &decl = tree.list(tree.file().decls).first()?;
    let Decl::Func(func) = decl.kind() else {
        return None;
    };
    if !file.errors().is_empty() {
        return None;
    }
    bare(file, tree.get(func).ty.into())
}

/// `x` of `file` printed as Go prints a node without a file set.
fn bare(file: &File, x: ExprId) -> Option<String> {
    let config = Config {
        mode: Mode::NONE,
        tabwidth: 8,
        indent: 0,
    };
    let source = Source {
        src: file.src(),
        tree: file.tree(),
        lines: &[],
    };
    String::from_utf8(print_bare(config, source, x).ok()?).ok()
}
