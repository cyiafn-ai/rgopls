//! The instances of generic types of a package as the recorder
//! writes them: the last part of an answer.

use gosyntax::ast::Expr;
use gotypes::{Qualifier, Store, Type, TypeId, expand, type_string, unalias, under};

use super::render::Writer;
use crate::Instantiation;

/// An instance that the source writes, with the file and the
/// expression that is the name of its generic type.
pub(super) type Made = (usize, gosyntax::ast::ExprId, Instantiation);

/// The instances that the source writes, in the order of the names
/// of their generic types.
pub(super) fn written(writer: &Writer<'_>) -> Vec<Made> {
    let mut found = Vec::new();
    for (file, info, _) in writer.each_file() {
        let made = |x| {
            let Expr::Ident(name) = gosyntax::ast::ExprId::kind(x) else {
                return None;
            };
            Some((file, x, info.instance(name)?))
        };
        found.extend(writer.exprs(file).filter_map(made));
    }
    found
}

/// The type under each of the instances `made`, which is found when
/// it is asked for, as the recorder asks: none where Go panics.
pub(super) fn unders(store: &mut Store, made: &[Made]) -> Vec<Option<TypeId>> {
    let under = |&(_, _, instance): &Made| {
        // An instance of an alias is what it stands for.
        let typ = unalias(store, instance.typ);
        if matches!(store.types.get(typ), Type::Named(_)) {
            expand(store, typ)
        } else {
            under(store, typ)
        }
    };
    made.iter().map(under).collect()
}

/// Each instance of `made`: where the name of the generic type is,
/// the type arguments, the instance and the type under it, which is
/// the one of `unders` at its place.
pub(super) fn instances(writer: &Writer<'_>, made: &[Made], unders: &[Option<TypeId>]) -> String {
    let store = writer.store;
    let text = |typ| type_string(store, Some(typ), Qualifier::Path);
    let mut lines = Vec::new();
    for (&(file, name, instance), under) in made.iter().zip(unders) {
        let Some(source) = writer.sources.get(file) else {
            continue;
        };
        let targs = instance.targs.of(&store.types.pools().types);
        let targs: Vec<String> = targs.iter().map(|&targ| text(targ)).collect();
        lines.push(format!(
            "{} [{}] {} under {}",
            writer.in_file(file, source.parsed.tree.pos(name)),
            targs.join(", "),
            text(instance.typ),
            under.map_or_else(|| "panics".to_owned(), text)
        ));
    }
    lines.join("\n")
}
