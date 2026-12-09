//! The packages on which `go/types` may never end, which the recorder
//! does not ask it about.

use gosyntax::ast::{Decl, Expr, GenDecl, Spec, TypeSpec, unparen};

use crate::Source;

/// A type declaration: its file and its spec.
type Declared = (usize, TypeSpec);

/// The name that the declaration `spec` gives its type.
fn name<'a>(sources: &[Source<'a>], (file, spec): Declared) -> Option<&'a [u8]> {
    let source = sources.get(file)?;
    Some(source.parsed.tree.get(spec.name).name(source.src))
}

/// The first declaration of the type that the declaration `from` names
/// as its whole right-hand side, parentheses apart.
fn named(sources: &[Source<'_>], specs: &[Declared], from: Declared) -> Option<usize> {
    let source = sources.get(from.0)?;
    let tree = &source.parsed.tree;
    let Expr::Ident(id) = unparen(tree, from.1.ty).kind() else {
        return None;
    };
    let wanted = tree.get(id).name(source.src);
    specs
        .iter()
        .position(|&spec| name(sources, spec) == Some(wanted))
}

/// Whether type declarations of the package name each other in a ring
/// that has a right-hand side in parentheses: `namesRing` of the
/// recorder, which says why.
pub(super) fn names_ring(sources: &[Source<'_>]) -> bool {
    let mut specs: Vec<Declared> = Vec::new();
    for (file, source) in sources.iter().enumerate() {
        let tree = &source.parsed.tree;
        for decl in tree.list(tree.file().decls) {
            let Decl::Gen(decl) = decl.kind() else {
                continue;
            };
            let kinds = tree.list(tree.get::<GenDecl>(decl).specs).iter();
            specs.extend(kinds.filter_map(|spec| match spec.kind() {
                Spec::Type(spec) => Some((file, tree.get(spec))),
                Spec::Value(_) | Spec::Import(_) => None,
            }));
        }
    }
    (0..specs.len()).any(|start| {
        let mut path = Vec::new();
        let mut at = Some(start);
        while let Some(spec) = at.filter(|spec| !path.contains(spec)) {
            path.push(spec);
            at = specs
                .get(spec)
                .and_then(|&from| named(sources, &specs, from));
        }
        let ring = at.and_then(|at| path.iter().position(|&spec| spec == at));
        let ring = ring.and_then(|from| path.get(from..)).unwrap_or_default();
        ring.iter().any(|&spec| {
            let spec = specs.get(spec);
            spec.is_some_and(|(_, spec)| matches!(spec.ty.kind(), Expr::Paren(_)))
        })
    })
}
