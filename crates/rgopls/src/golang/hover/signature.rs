//! The first line of the hover of a name: gopls's `objectString`,
//! which writes a function with the name of its receiver
//! (`gotypes::method_string`) and a constant with its value.

use goconstant::Kind;
use gofmt::{Config, Mode, print_expr};
use gosyntax::ast::{Node, Pos, Spec};
use gotypes::path as import_path;
use gotypes::{ObjId, ObjKind, Spelling, Store, method_string, object_string};

use super::File;
use super::decl::Declared;
use crate::duration;

/// Where a name is declared: its file, what gopls reads of its
/// declaration, and where the name starts.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    /// The file.
    pub file: &'a File,
    /// What gopls reads of the declaration.
    pub declared: Declared,
    /// Where the name starts.
    pub pos: Pos,
}

/// The text of the expression that declares the constant named at
/// the place, as Go prints it with the lines of its file: none where
/// its spec gives no value for it.
fn declaration(
    Place {
        file,
        declared,
        pos,
    }: Place<'_>,
) -> Option<String> {
    let tree = file.tree();
    let Spec::Value(spec) = declared.spec?.kind() else {
        return None;
    };
    let spec = tree.get(spec);
    let names = tree.list(spec.names);
    let at = names
        .iter()
        .position(|&name| tree.pos(Node::from(name)) == pos)?;
    let &value = tree.list(spec.values).get(at)?;
    let config = Config {
        mode: Mode::NONE,
        tabwidth: 8,
        indent: 0,
    };
    let printed = print_expr(config, file.source(), value).ok()?;
    Some(String::from_utf8_lossy(&printed).into_owned())
}

/// What gopls writes after the text of the constant `obj`: ` = ` and
/// its value, or the expression that declares it with the value in a
/// comment where the two differ. A duration of package `time` has the
/// value written as a duration in the comment.
fn value(store: &Store, obj: ObjId, place: Place<'_>) -> String {
    let Some(value) = store.objects.value(obj) else {
        return String::new();
    };
    let given = value.to_string();
    let written = (value.kind() != Kind::String)
        .then(|| declaration(place))
        .flatten();
    let (shown, mut comment) = match written {
        Some(written) => (written, given),
        None => (given, String::new()),
    };
    let typ = store.objects.get(obj).and_then(|object| object.typ);
    let named = typ
        .and_then(|typ| gotypes::as_named(store, gotypes::unalias(store, typ)))
        .and_then(|named| store.types.named(named))
        .and_then(|named| store.objects.get(named.obj));
    let is_duration = named.is_some_and(|object| {
        let pkg = object.pkg.map_or("", |pkg| import_path(store, pkg));
        pkg == "time" && store.names.get(object.name) == "Duration"
    });
    if is_duration
        && value.kind() == Kind::Int
        && let Ok((nanos, true)) = goconstant::int64_val(value)
    {
        comment = duration::format(nanos);
    }
    if comment == shown {
        comment.clear();
    }
    if comment.is_empty() {
        format!(" = {shown}")
    } else {
        format!(" = {shown} // {comment}")
    }
}

/// gopls's `objectString` of `obj`, whose declaring name is at
/// `place`.
pub fn object(store: &Store, obj: ObjId, spelling: Spelling<'_>, place: Place<'_>) -> String {
    let Some(object) = store.objects.get(obj) else {
        return String::new();
    };
    match object.kind {
        ObjKind::Func { .. } => method_string(store, obj, spelling),
        ObjKind::Const(_) => {
            let mut out = object_string(store, obj, spelling);
            out.push_str(&value(store, obj, place));
            out
        }
        ObjKind::PkgName { .. }
        | ObjKind::TypeName
        | ObjKind::Var { .. }
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => object_string(store, obj, spelling),
    }
}
