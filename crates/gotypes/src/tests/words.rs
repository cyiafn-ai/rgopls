//! The words of a program of types that make more than a plain type.

use goconstant::make_int64;
use gosyntax::ast::Pos;

use super::machine::{Item, Machine, Word};
use crate::{
    ObjId, ObjKind, Object, Signature, Term, Type, TypeId, VarKind, add_method, insert, new_alias,
    new_interface, new_named, new_signature, new_struct, new_type_param, set_constraint,
    set_type_params, set_underlying, settled, under,
};

/// Whether an object is a variable.
const fn is_var(kind: ObjKind) -> bool {
    matches!(kind, ObjKind::Var { .. })
}

/// Whether an object is a function.
const fn is_func(kind: ObjKind) -> bool {
    matches!(kind, ObjKind::Func { .. })
}

/// `struct:2:tag:tag` takes two fields.
pub fn strukt(machine: &mut Machine, word: &Word<'_>) -> Option<TypeId> {
    let fields = machine.objs(word.count(1)?, is_var)?;
    let tags = (2..word.0.len())
        .map(|at| Some(machine.store.names.intern(&word.text(at)?)))
        .collect::<Option<Vec<_>>>()?;
    new_struct(&mut machine.store, &fields, &tags)
}

/// `tuple:2` takes two variables. No variable is no tuple.
pub fn tuple(machine: &mut Machine, word: &Word<'_>) -> Option<TypeId> {
    let vars = machine.objs(word.count(1)?, is_var)?;
    machine.store.types.tuple(&vars)
}

/// `sig:params:results:variadic:receiver:receiver type parameters:type
/// parameters` takes them in the reverse order.
pub fn signature(machine: &mut Machine, word: &Word<'_>) -> Option<TypeId> {
    let results = machine.objs(word.count(2)?, is_var)?;
    let params = machine.objs(word.count(1)?, is_var)?;
    let tparams = machine.tparams(word.count(6)?)?;
    let rparams = machine.tparams(word.count(5)?)?;
    let recv = if word.flag(4) {
        Some(machine.obj_of(is_var)?)
    } else {
        None
    };
    let types = &mut machine.store.types;
    let signature = Signature {
        recv,
        params: types.tuple(&params),
        results: types.tuple(&results),
        variadic: word.flag(3),
        ..Signature::EMPTY
    };
    new_signature(&mut machine.store, signature, &rparams, &tparams)
}

/// `iface:methods:embeddeds` takes them. Go panics for a method without
/// a type.
pub fn interface(machine: &mut Machine, word: &Word<'_>) -> Option<TypeId> {
    let embeddeds = machine.types(word.count(2)?)?;
    let methods = machine.objs(word.count(1)?, is_func)?;
    new_interface(&mut machine.store, &methods, &embeddeds)
}

/// `union:2:10` is `~A | B`.
pub fn union(machine: &mut Machine, word: &Word<'_>) -> Option<TypeId> {
    let list = machine.types(word.count(1)?)?;
    let tildes = word.0.get(2)?.bytes().map(|tilde| tilde == b'1');
    let terms: Vec<Term> = list
        .iter()
        .zip(tildes)
        .map(|(&typ, tilde)| Term { tilde, typ })
        .collect();
    (!terms.is_empty() && terms.len() == list.len()).then(|| machine.store.types.union(&terms))
}

/// The words that make an object.
pub fn object(machine: &mut Machine, name: &str, word: &Word<'_>) -> Option<ObjId> {
    let var = match name {
        "var" => Some(VarKind::Package),
        "param" => Some(VarKind::Param),
        "field" => Some(VarKind::Field),
        _ => None,
    };
    let pkg = machine.pkg(word, 1)?.0;
    let text = machine.store.names.intern(&word.text(2)?);
    let typed = !matches!(name, "pkgname" | "label" | "tname");
    let typ = if typed { machine.typ()?.0 } else { None };
    let object = match (name, var) {
        (_, Some(VarKind::Field)) => Object::field(Pos::NONE, pkg, text, word.flag(3)),
        (_, Some(kind)) => Object::var(kind, Pos::NONE, pkg, text),
        ("pkgname", None) => Object::pkg_name(Pos::NONE, pkg, text, machine.pkg(word, 3)?.0?),
        ("label", None) => Object::label(Pos::NONE, pkg, text),
        ("func", None) => {
            let is_signature = |typ| matches!(machine.node(typ), Type::Signature(_));
            let object = Object::func(Pos::NONE, pkg, text);
            return Some(
                machine
                    .store
                    .objects
                    .push(object.of(typ.filter(|&typ| is_signature(typ)))),
            );
        }
        ("const", None) => {
            let object = Object::type_name(Pos::NONE, pkg, text).of(typ);
            let value = make_int64(word.number(3)?);
            return Some(machine.store.objects.push_const(object, value));
        }
        (_, None) => Object::type_name(Pos::NONE, pkg, text),
    };
    let object = if typed { object.of(typ) } else { object };
    Some(machine.store.objects.push(object))
}

/// The words that make or change a declared type.
pub fn declared(machine: &mut Machine, name: &str, word: &Word<'_>) -> Option<TypeId> {
    let is_type_name = |kind: ObjKind| kind == ObjKind::TypeName;
    let type_name = |machine: &mut Machine| {
        let pkg = machine.pkg(word, 1)?.0;
        let text = machine.store.names.intern(&word.text(2)?);
        Some(
            machine
                .store
                .objects
                .push(Object::type_name(Pos::NONE, pkg, text)),
        )
    };
    match name {
        "named" => {
            let underlying = machine.typ()?.0;
            let obj = machine.obj_of(is_type_name)?;
            new_named(&mut machine.store, obj, underlying, &[])
        }
        "setunder" => {
            let (underlying, named) = (machine.some_type()?, machine.some_type()?);
            set_underlying(&mut machine.store, named, underlying).then_some(named)
        }
        "addmethod" => {
            let (method, named) = (machine.obj_of(is_func)?, machine.some_type()?);
            add_method(&mut machine.store, named, method).then_some(named)
        }
        "tparam" => {
            let constraint = machine.typ()?.0;
            let obj = type_name(machine)?;
            new_type_param(&mut machine.store, obj, constraint)
        }
        "setconstraint" => {
            let (bound, param) = (machine.some_type()?, machine.some_type()?);
            set_constraint(&mut machine.store, param, bound).then_some(param)
        }
        "alias" => {
            let rhs = machine.some_type()?;
            let obj = type_name(machine)?;
            Some(new_alias(&mut machine.store, obj, rhs))
        }
        _ => {
            let typ = machine.some_type()?;
            settled(&mut machine.store, |store| under(store, typ))
        }
    }
}

/// The words that mark a type and leave it there.
pub fn marked(machine: &mut Machine, name: &str, word: &Word<'_>) -> Option<Item> {
    if name == "implicit" {
        let typ = machine.some_type()?;
        let Type::Interface(at) = machine.node(typ) else {
            return None;
        };
        let interface = machine.store.types.interface_mut(at)?;
        if interface.methods.is_empty() && interface.embeddeds.is_empty() {
            return None;
        }
        interface.implicit = true;
        return Some(Item::Type(Some(typ)));
    }
    let tparams = machine.tparams(word.count(1)?)?;
    let typ = machine.typ()?.0;
    let declared = typ.filter(|&typ| matches!(machine.node(typ), Type::Named(_) | Type::Alias(_)));
    if let Some(typ) = declared
        && !set_type_params(&mut machine.store, typ, &tparams)
    {
        return None;
    }
    Some(Item::Type(typ))
}

/// The object that declares the type `typ`.
fn declaring(machine: &Machine, typ: TypeId) -> Option<ObjId> {
    let types = &machine.store.types;
    let node = types.get(typ);
    if let Type::Named(at) = node {
        Some(types.named(at)?.obj)
    } else if let Type::Alias(at) = node {
        Some(types.alias(at)?.obj)
    } else if let Type::TypeParam(param) = node {
        Some(param.obj)
    } else {
        None
    }
}

/// The remaining words.
pub fn other(machine: &mut Machine, name: &str, word: &Word<'_>) -> Option<Item> {
    match name {
        "declare" => {
            let obj = machine.obj()?;
            let pkg = machine.store.objects.get(obj)?.pkg?;
            let scope = machine.store.packages.get(pkg)?.scope;
            insert(&mut machine.store, scope, obj);
            Some(Item::Obj(obj))
        }
        "obj" => {
            let typ = machine.some_type()?;
            declaring(machine, typ).map(Item::Obj)
        }
        "typeof" => {
            let obj = machine.obj()?;
            Some(Item::Type(machine.store.objects.get(obj)?.typ))
        }
        "settype" => {
            // Gives a variable a type after what it is in was made,
            // which is how a type gets inside itself.
            let typ = machine.typ()?;
            let obj = machine.obj()?;
            machine.store.objects.get_mut(obj)?.typ = typ.0;
            Some(Item::Obj(obj))
        }
        "swap" => {
            let (top, below) = (machine.stack.pop()?, machine.stack.pop()?);
            machine.stack.push(top);
            Some(below)
        }
        "roll" => {
            // The top goes below as many as the word says.
            let top = machine.stack.pop()?;
            let at = machine.stack.len().checked_sub(word.count(1)?)?;
            machine.stack.insert(at, top);
            machine.stack.pop()
        }
        _ => None,
    }
}
