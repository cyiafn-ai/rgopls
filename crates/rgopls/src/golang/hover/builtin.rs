//! The hover of a built-in: gopls's `hoverBuiltin`, which shows the
//! declaration of the name in the file that stands for Go's
//! `builtin.go` or `unsafe.go`.

use std::sync::Arc;

use gofmt::{Config, Mode, print_decl};
use gosyntax::ast::{Decl, Expr, Node};
use gotypes::{ObjId, Qualifier, Store, Type, object_string};
use protocol::{MapError, Range};

use super::super::definition::builtin;
use super::super::find::innermost;
use super::{File, Hover, Told, Unbuilt};

/// The types that `builtin.go` makes up for its declarations, and
/// what gopls's `replacer` writes in their place.
const FAKES: [(&str, &str); 3] = [
    ("ComplexType", "complex128"),
    ("FloatType", "float64"),
    ("IntegerType", "int"),
];

/// The file that stands for Go's `builtin.go` or `unsafe.go` and
/// declares a built-in, or why there is none.
pub type Standing = Result<Arc<File>, Hover>;

/// What gopls shows for the built-in `obj`, whose declaration is in
/// the file `standing` gives. `Err` holds what the hover is instead:
/// gopls's error, or what is not built.
///
/// # Errors
///
/// gopls's, where there is no such file or it does not declare the
/// name, and [`Unbuilt::Deep`] for a declaration that nests too deep
/// to print.
pub fn told<F: FnOnce() -> Standing>(
    store: &Store,
    obj: ObjId,
    standing: F,
) -> Result<Told, Hover> {
    let Some(object) = store.objects.get(obj) else {
        return Err(Hover::Nothing);
    };
    // Go's `Object.String`.
    let single_line = object_string(store, obj, Qualifier::Path);
    let name = store.names.get(object.name);
    // The method of `error` is shown without its declaration.
    if name == "Error" {
        return Ok(Told {
            signature: single_line.clone(),
            single_line,
            ..Told::default()
        });
    }
    let file = standing()?;
    let Some(decl) = builtin::decl(&file, name) else {
        let error = format!("internal error: no object for {name}");
        return Err(Hover::Failed(error.into()));
    };
    let (tree, src) = (file.tree(), file.src());
    let doc = match decl.kind() {
        Decl::Gen(gen_decl) => tree.get(gen_decl).doc,
        Decl::Func(func) => tree.get(func).doc,
        Decl::Bad(_) => None,
    };
    let config = Config {
        mode: Mode::NONE,
        tabwidth: 8,
        indent: 0,
    };
    let printed = print_decl(config, file.source(), decl);
    let printed = printed.map_err(|_too_deep| Hover::Unbuilt(Unbuilt::Deep))?;
    let mut signature = String::from_utf8_lossy(&printed).into_owned();
    for (fake, common) in FAKES {
        signature = signature.replace(fake, common);
    }
    let documentation = doc.map_or_else(Vec::new, |doc| tree.get(doc).text(tree, src));
    Ok(Told {
        signature,
        single_line,
        synopsis: String::from_utf8_lossy(&doccomment::synopsis(&documentation)).into_owned(),
        documentation: String::from_utf8_lossy(&documentation).into_owned(),
        symbol_name: name.to_owned(),
        link_path: "builtin".to_owned(),
        link_anchor: name.to_owned(),
        ..Told::default()
    })
}

/// The method `Error` of the type `error`.
fn error_method(store: &Store) -> Option<ObjId> {
    let under = gotypes::under(store, store.universe.error)?;
    let Type::Interface(at) = store.types.get(under) else {
        return None;
    };
    let methods = store.types.interface(at).methods;
    methods.of(&store.types.pools().objs).first().copied()
}

/// What the selection `selection` in `file`, which stands for Go's
/// `builtin.go`, gets: the hover of the built-in that a name there
/// names, which gopls looks up in the universe by the name alone.
///
/// # Errors
///
/// gopls's, when the selection is not in the file.
pub fn in_file(file: &Arc<File>, store: &Store, selection: Range) -> Result<Hover, MapError> {
    let (start, end) = file.positions(selection)?;
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), start, end);
    let Some(&Node::Expr(x)) = path.last() else {
        return Ok(Hover::Nothing);
    };
    let Expr::Ident(id) = x.kind() else {
        return Ok(Hover::Nothing);
    };
    let ident = tree.get(id);
    let name = ident.name(file.src());
    let obj = if name == b"Error" {
        error_method(store)
    } else {
        let name = str::from_utf8(name)
            .ok()
            .and_then(|name| store.names.find(name));
        name.and_then(|name| store.scopes.lookup(store.universe.scope, name))
    };
    let Some(obj) = obj else {
        return Ok(Hover::Nothing);
    };
    let Some(range) = file.range(ident.pos, ident.end()) else {
        return Ok(Hover::Unbuilt(Unbuilt::Unplaced));
    };
    Ok(match told(store, obj, || Ok(Arc::clone(file))) {
        Ok(told) => Hover::Told(range, Box::new(told)),
        Err(hover) => hover,
    })
}
