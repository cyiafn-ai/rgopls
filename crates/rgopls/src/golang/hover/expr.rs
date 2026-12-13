//! The hover of an expression that is no name and no constant: what
//! kind of expression it is, and its type.

use gosyntax::ast::{Expr, ExprId, ImportSpec, Node, Tree};
use gosyntax::literal::unquote_bytes;
use gotypes::{TypeId, file_type_string};

use super::{File, Hover, Told, Types, Unbuilt};

/// What kind of expression `x` is, in the words of x/tools'
/// `astutil.NodeDescription`.
fn description(tree: &Tree, x: ExprId) -> String {
    let words = match x.kind() {
        Expr::Bad(_) => "bad expression",
        Expr::Ident(_) => "identifier",
        Expr::Ellipsis(_) => "ellipsis",
        Expr::BasicLit(_) => "basic literal",
        Expr::FuncLit(_) => "function literal",
        Expr::CompositeLit(_) => "composite literal",
        Expr::Paren(paren) => {
            return format!("parenthesized {}", description(tree, tree.get(paren).x));
        }
        Expr::Selector(_) => "selector",
        Expr::Index(_) => "index expression",
        Expr::IndexList(_) => "index list expression",
        Expr::Slice(_) => "slice expression",
        Expr::TypeAssert(_) => "type assertion",
        Expr::Call(call) => {
            let call = tree.get(call);
            if call.args.len() == 1 && !call.ellipsis.is_valid() {
                "function call (or conversion)"
            } else {
                "function call"
            }
        }
        Expr::Star(_) => "*-operation",
        Expr::Unary(unary) => {
            return format!("unary {} operation", tree.get(unary).op.as_str());
        }
        Expr::Binary(binary) => {
            return format!("binary {} operation", tree.get(binary).op.as_str());
        }
        Expr::KeyValue(_) => "key/value association",
        Expr::ArrayType(_) => "array type",
        Expr::StructType(_) => "struct type",
        Expr::FuncType(_) => "function type",
        Expr::InterfaceType(_) => "interface type",
        Expr::MapType(_) => "map type",
        Expr::ChanType(_) => "channel type",
    };
    words.to_owned()
}

/// The imports of `file` that have a name other than `_`: the import
/// path and the name, as x/tools' `FileQualifier` gathers them.
fn renamed(file: &File) -> Vec<(String, String)> {
    let (tree, src) = (file.tree(), file.src());
    let named = |spec: &ImportSpec| {
        let name = tree.get(spec.name?).name(src);
        let path = tree.get(spec.path).value(src);
        // A path that is no string literal is the empty path there,
        // which no package has.
        let path = unquote_bytes(&path).ok()?;
        (name != b"_").then(|| {
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (text(&path), text(name))
        })
    };
    tree.all::<ImportSpec>().iter().filter_map(named).collect()
}

/// The hover of the expression `x` of `file`, which has the type
/// `typ` and no value: its kind as the first sentence and its type,
/// as the file would write it, as the documentation.
pub fn typed(file: &File, types: Types<'_>, x: ExprId, typ: TypeId) -> Hover {
    let tree = file.tree();
    let node = Node::Expr(x);
    let Some(range) = file.range(tree.pos(node), tree.end(node)) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    let renamed = renamed(file);
    let renamed: Vec<(&str, &str)> = renamed
        .iter()
        .map(|(path, name)| (path.as_str(), name.as_str()))
        .collect();
    let told = Told {
        synopsis: description(tree, x),
        documentation: file_type_string(types.store, Some(typ), types.pkg, &renamed),
        ..Told::default()
    };
    Hover::Told(range, told)
}
