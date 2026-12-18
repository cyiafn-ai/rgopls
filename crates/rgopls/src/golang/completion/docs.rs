//! The documentation of an item: which object it shows, and the doc
//! comment of that object as gopls's `HoverDocForObject` gives it.

use gosyntax::ast::Pos;
use gotypes::{ObjId, ObjKind, is_type_param};

use super::super::File;
use super::super::hover::decl::declared;
use super::candidate::{Obj, made_obj};
use super::{Completer, Switches};

/// The object whose documentation the item of `obj` shows, as gopls
/// shows it where the settings ask for it.
pub(super) fn documented(c: &Completer<'_>, obj: Obj) -> Option<ObjId> {
    if !c.opts.has(Switches::DOCUMENTATION) {
        return None;
    }
    let id = match obj {
        Obj::Real(id) => id,
        Obj::Made(_) => made_obj(c, obj)?.stands_for.as_ref()?.origin,
    };
    let object = c.store.objects.get(id)?;
    let param_type = matches!(object.kind, ObjKind::TypeName)
        && object.typ.is_some_and(|t| is_type_param(c.store, t));
    (object.pos.is_valid() && !param_type).then_some(id)
}

/// The documentation of the object declared at `pos` in `file`, whole
/// where `full` or else its first sentence, and whether it says the
/// object is deprecated: gopls's `HoverDocForObject` as `item` reads
/// it.
#[must_use]
pub fn documentation(file: &File, pos: Pos, full: bool) -> (String, bool) {
    let Some(group) = declared(file, pos).doc else {
        return (String::new(), false);
    };
    let (tree, src) = (file.tree(), file.src());
    let comment = tree.get(group);
    let text = comment.text(tree, src);
    let text = String::from_utf8_lossy(&text).into_owned();
    let comments = tree.list(comment.list);
    let line = matches!(comments, [one] if one.text(src).starts_with(b"//"));
    let deprecated = text.split("\n\n").any(|p| p.starts_with("Deprecated: "))
        || line && text.contains("Deprecated: ");
    if full {
        (text, deprecated)
    } else {
        let short = String::from_utf8_lossy(&doccomment::synopsis(text.as_bytes())).into_owned();
        (short, deprecated)
    }
}
