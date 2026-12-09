//! The type sets of a package as the recorder writes them: the last
//! part of an answer.

use gosyntax::ast::Expr;
use gotypes::{Qualifier, Terms, Type, object_string, type_set, type_string};

use super::render::Writer;

/// The terms of a type set: `all` for every type, or the terms in
/// braces.
fn terms_text(writer: &Writer<'_>, terms: &Terms) -> String {
    let Terms::Of(terms) = terms else {
        return "all".to_owned();
    };
    let term = |term: &gotypes::Typed| {
        let tilde = if term.tilde { "~" } else { "" };
        let typ = type_string(writer.store, Some(term.at.typ), Qualifier::Path);
        format!("{tilde}{typ}")
    };
    let terms: Vec<String> = terms.iter().map(term).collect();
    format!("{{{}}}", terms.join(" | "))
}

/// The type set that each interface type as written ended with: its
/// methods, each with the place that declares it, its terms, and
/// whether it is limited to comparable types.
pub(super) fn type_sets(writer: &Writer<'_>) -> String {
    let store = writer.store;
    let mut lines = Vec::new();
    for (file, info, tree) in writer.each_file() {
        let written = |x| matches!(x, Expr::InterfaceType(_));
        for x in writer.exprs(file).filter(|x| written(x.kind())) {
            let typ = info.type_of(x).map(|found| found.typ);
            let Some(typ) = typ.filter(|&typ| matches!(store.types.get(typ), Type::Interface(_)))
            else {
                continue;
            };
            let Some(set) = type_set(store, typ) else {
                continue;
            };
            let method = |method: &gotypes::Method| {
                let pos = store.objects.get(method.obj).map(|object| object.pos);
                format!(
                    "{}@{}",
                    object_string(store, method.obj, Qualifier::Path),
                    writer.at(pos.unwrap_or_default())
                )
            };
            let methods: Vec<String> = set.methods.iter().map(method).collect();
            lines.push(format!(
                "{}:{} [{}] {} comparable={}",
                writer.in_file(file, tree.pos(x)),
                writer.in_file(file, tree.end(x)),
                methods.join("; "),
                terms_text(writer, &set.terms),
                set.comparable
            ));
        }
    }
    lines.join("\n")
}
