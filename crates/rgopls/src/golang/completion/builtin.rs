//! What the built-in functions say: what their arguments should be
//! (gopls's `builtin.go`) and their signatures as the file of the
//! built-ins writes them (gopls's `NewBuiltinSignature`).

use gofmt::{Config, Mode};
use gosyntax::ast::{CallExpr, Decl, Expr, FuncDecl, Id};
use gotypes::{Basic, ObjId, Type, under};

use super::Completer;
use super::infer::{Inference, Penalized};
use super::place::{expr_at, obj_chain, type_of};
use super::types::{Kinds, deslice};
use crate::golang::File;

/// The signature of a built-in function as gopls writes it: its
/// parameters and results.
#[derive(Clone, Debug, Default)]
pub struct BuiltinSignature {
    /// The parameters, each with its name.
    pub params: Vec<String>,
    /// The results.
    pub results: Vec<String>,
    /// Whether the results go in parentheses.
    pub result_parens: bool,
}

impl BuiltinSignature {
    /// The signature after `func`: gopls's `signature.Format`.
    pub fn format(&self) -> String {
        let mut out = format!("({})", self.params.join(", "));
        if !self.results.is_empty() {
            out.push(' ');
        }
        let results = self.results.join(", ");
        if self.result_parens {
            out.push('(');
            out.push_str(&results);
            out.push(')');
        } else {
            out.push_str(&results);
        }
        out
    }
}

/// The first declaration of a function named `name` in `file`, without
/// a receiver: gopls's `findFunc`, which also finds a built-in in the
/// file of the built-ins.
pub(super) fn find_func(file: &File, name: &str) -> Option<FuncDecl> {
    let tree = file.tree();
    tree.list(tree.file().decls).iter().find_map(|decl| {
        let Decl::Func(id) = decl.kind() else {
            return None;
        };
        let func = tree.get(id);
        (func.recv.is_none() && tree.get(func.name).name(file.src()) == name.as_bytes())
            .then_some(func)
    })
}

/// The parameters or results `list` of a declaration of the file of
/// the built-ins, as gopls's `formatFieldList` writes them, and whether
/// results go in parentheses.
fn field_list(
    file: &File,
    list: Option<Id<gosyntax::ast::FieldList>>,
    variadic: bool,
) -> (Vec<String>, bool) {
    let Some(list) = list else {
        return (Vec::new(), false);
    };
    let tree = file.tree();
    let config = Config {
        mode: Mode::USE_SPACES.with(Mode::TAB_INDENT),
        tabwidth: 4,
        indent: 0,
    };
    let mut parens = false;
    let mut result = Vec::new();
    for (i, field) in tree.list(tree.get(list).list).iter().enumerate() {
        if i >= 1 {
            parens = true;
        }
        let Ok(printed) = gofmt::print_expr(config, file.source(), field.ty) else {
            continue;
        };
        let typ = String::from_utf8_lossy(&printed)
            .replace("ComplexType", "complex128")
            .replace("FloatType", "float64")
            .replace("IntegerType", "int");
        let names = tree.list(field.names);
        if names.is_empty() {
            result.push(typ.clone());
        }
        for &name in names {
            let name = tree.get(name).name(file.src());
            if name.is_empty() {
                result.push(typ.clone());
            } else {
                parens |= i == 0;
                result.push(format!("{} {typ}", String::from_utf8_lossy(name)));
            }
        }
    }
    if variadic && let Some(last) = result.last_mut() {
        *last = last.replacen("[]", "...", 1);
    }
    (result, parens)
}

/// The signature of the built-in `name`: gopls's `NewBuiltinSignature`.
pub fn signature(file: &File, name: &str) -> Option<BuiltinSignature> {
    let decl = find_func(file, name)?;
    let tree = file.tree();
    let ty = tree.get(decl.ty);
    let params = tree.list(tree.get(ty.params).list);
    let variadic = params
        .last()
        .is_some_and(|last| matches!(last.ty.kind(), Expr::Ellipsis(_)));
    let (params, _) = field_list(file, Some(ty.params), variadic);
    let (results, result_parens) = field_list(file, ty.results, false);
    Some(BuiltinSignature {
        params,
        results,
        result_parens,
    })
}

/// The kinds the argument at the place of a call of the built-in
/// `obj` should have: gopls's `builtinArgKind`.
pub(super) fn builtin_arg_kind(c: &Completer<'_>, obj: ObjId, call: Id<CallExpr>) -> Kinds {
    let Some(file) = c.sources.builtin.as_deref() else {
        return Kinds::default();
    };
    let name = gotypes::name(c.store, obj);
    let Some(decl) = find_func(file, name) else {
        return Kinds::default();
    };
    let tree = file.tree();
    let at = expr_at(c, c.tree().list(c.tree().get(call).args), c.pos);
    let fields = tree.list(tree.get(tree.get(decl.ty).params).list);
    let Some(field) = fields.get(at) else {
        return Kinds::default();
    };
    let kind = field.ty.kind();
    if matches!(kind, Expr::ChanType(_)) {
        Kinds::CHAN
    } else if matches!(kind, Expr::ArrayType(_)) {
        Kinds::SLICE
    } else if matches!(kind, Expr::MapType(_)) {
        Kinds::MAP
    } else if let Expr::Ident(id) = kind
        && tree.get(id).name(file.src()) == b"Type"
    {
        match name {
            "make" => Kinds::CHAN.and(Kinds::SLICE).and(Kinds::MAP),
            "len" => Kinds::SLICE
                .and(Kinds::MAP)
                .and(Kinds::ARRAY)
                .and(Kinds::STRING)
                .and(Kinds::CHAN),
            "cap" => Kinds::SLICE.and(Kinds::ARRAY).and(Kinds::CHAN),
            _ => Kinds::default(),
        }
    } else {
        Kinds::default()
    }
}

/// What the argument at the place of a call of `append` should be.
fn append_arg(c: &mut Completer<'_>, inf: &mut Inference, parent: &Inference, id: Id<CallExpr>) {
    let tree = c.tree();
    let call = tree.get(id);
    let args = tree.list(call.args);
    let at = expr_at(c, args, c.pos);
    let arg_type = |n: usize| {
        let &x = args.get(n)?;
        type_of(c, x)
    };
    if at == 0 {
        inf.obj_type = parent.obj_type;
        if parent.variadic {
            inf.obj_type = inf.obj_type.and_then(|t| c.made_type(Type::Slice(t)));
        }
        return;
    }
    inf.obj_type = arg_type(0).or(parent.obj_type);
    let Some(typ) = inf.obj_type else {
        return;
    };
    if !call.ellipsis.is_valid() {
        inf.obj_type = deslice(c.store, typ);
        inf.variadic = at == 1 && args.len() <= 2;
    }
    let chain = args.first().map_or_default(|&x| obj_chain(c, x));
    if !chain.is_empty() {
        inf.penalized.push(Penalized {
            chain,
            penalty: 0.9,
        });
    }
}

/// What the argument at the place of a call of the built-in `obj`
/// should be, from what the call itself should be: gopls's
/// `builtinArgType`.
pub(super) fn builtin_arg_type(
    c: &mut Completer<'_>,
    obj: ObjId,
    id: Id<CallExpr>,
    parent: &Inference,
) -> Inference {
    let tree = c.tree();
    let call = tree.get(id);
    let args = tree.list(call.args);
    let at = expr_at(c, args, c.pos);
    let mut inf = Inference {
        type_name: parent.type_name.clone(),
        modifiers: parent.modifiers.clone(),
        ..Inference::default()
    };
    let arg_type = |n: usize| {
        let &x = args.get(n)?;
        type_of(c, x)
    };
    match gotypes::name(c.store, obj) {
        "append" => append_arg(c, &mut inf, parent, id),
        "delete" => {
            if at > 0
                && let Some(first) = arg_type(0)
                && let Some(Type::Map(map)) = under(c.store, first).map(|u| c.store.types.get(u))
            {
                inf.obj_type = Some(map.key);
            }
        }
        "copy" => {
            let (t1, t2) = (arg_type(0), args.get(1).and_then(|&x| type_of(c, x)));
            if at == 1 && t1.is_some() {
                inf.obj_type = t1;
            } else if at == 0 && t2.is_some() {
                inf.obj_type = t2;
            }
        }
        "new" => {
            let version = gover::version::lang(&c.goversion);
            if gover::version::compare(&version, "go1.26").is_lt() {
                inf.type_name.wanted = true;
            }
            if let Some(typ) = parent.obj_type
                && let Some(Type::Pointer(elem)) = under(c.store, typ).map(|u| c.store.types.get(u))
            {
                inf.obj_type = Some(elem);
            }
        }
        "make" => {
            if at == 0 {
                inf.type_name.wanted = true;
                inf.obj_type = parent.obj_type;
            } else {
                inf.obj_type = Some(Basic::UntypedInt.id());
            }
        }
        _ => {}
    }
    inf
}
