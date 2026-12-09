//! The plan of the text of a type: the pieces that the writer of
//! `typestring.rs` writes one after the other.

use crate::id::{List, ObjId, PkgId, TypeId};
use crate::names::Name;
use crate::store::Store;
use crate::tparams::{Piece, type_param_pieces};
use crate::types::{Chan, ChanDir, Interface, Signature, Struct, Type};

/// A piece of the work that is left.
#[derive(Clone, Copy)]
pub enum Step {
    /// Write a type, or `<nil>` for none.
    Type(Option<TypeId>),
    /// The type that was entered last is written.
    Leave,
    /// Write a text.
    Text(&'static str),
    /// Write a name.
    Name(Name),
    /// Write a name in quotes, with a space before it.
    Tag(Name),
    /// Write a number.
    Int(i64),
    /// Write the name of a type with its package.
    TypeName(ObjId),
    /// Write the fields of a struct from the field `at`, and the brace.
    Fields(Struct, usize),
    /// Write the name of a parameter and a space, where names are
    /// written.
    Param(Name),
    /// Write the package of a field as a comment.
    Package(Option<PkgId>),
}

/// The name of Go's struct for the kind of `node`, as the text of a cycle
/// has it.
pub const fn kind_name(node: Type) -> &'static str {
    match node {
        Type::Basic(_) => "Basic",
        Type::Array(_) => "Array",
        Type::Slice(_) => "Slice",
        Type::Pointer(_) => "Pointer",
        Type::Map(_) => "Map",
        Type::Chan(_) => "Chan",
        Type::Tuple(_) => "Tuple",
        Type::Struct(_) => "Struct",
        Type::Union(_) => "Union",
        Type::TypeParam(_) => "TypeParam",
        Type::Signature(_) => "Signature",
        Type::Interface(_) => "Interface",
        Type::Named(_) => "Named",
        Type::Alias(_) => "Alias",
    }
}

/// Plans the text of the type `typ`, which is `node`. A basic type has no
/// plan: the writer writes it when it enters it.
pub fn type_steps(store: &Store, typ: TypeId, node: Type, steps: &mut Vec<Step>) {
    let types = &store.types;
    match node {
        Type::Basic(_) => {}
        Type::Array(array) => steps.extend([
            Step::Text("["),
            Step::Int(array.len.get()),
            Step::Text("]"),
            Step::Type(Some(array.elem)),
        ]),
        Type::Slice(elem) => steps.extend([Step::Text("[]"), Step::Type(Some(elem))]),
        Type::Pointer(base) => steps.extend([Step::Text("*"), Step::Type(Some(base))]),
        Type::Map(map) => steps.extend([
            Step::Text("map["),
            Step::Type(Some(map.key)),
            Step::Text("]"),
            Step::Type(Some(map.elem)),
        ]),
        Type::Chan(chan) => chan_steps(store, chan, steps),
        Type::Tuple(vars) => tuple_steps(store, vars.of(&types.pools().objs), false, steps),
        Type::Struct(strukt) => steps.extend([Step::Text("struct{"), Step::Fields(strukt, 0)]),
        Type::Union(terms) => union_steps(store, terms, steps),
        Type::TypeParam(param) => type_param_steps(store, param.obj, steps),
        Type::Signature(at) => {
            steps.push(Step::Text("func"));
            signature_steps(store, types.signature(at), steps);
        }
        Type::Interface(at) => interface_steps(store, typ, types.interface(at), steps),
        Type::Named(at) => {
            if let Some(named) = types.named(at) {
                let inst = named.inst.and_then(|inst| store.instances.get(inst));
                let targs = inst.map_or(List::EMPTY, |inst| inst.targs);
                declared_steps(store, named.obj, (targs, named.tparams), steps);
            }
        }
        Type::Alias(at) => {
            if let Some(alias) = types.alias(at) {
                declared_steps(store, alias.obj, (alias.targs, alias.tparams), steps);
            }
        }
    }
}

/// Plans the name of a defined type or an alias with its type arguments,
/// or with its type parameters when it has none.
fn declared_steps(
    store: &Store,
    obj: ObjId,
    (targs, tparams): (List<TypeId>, List<TypeId>),
    steps: &mut Vec<Step>,
) {
    steps.push(Step::TypeName(obj));
    if !(targs.is_empty() && tparams.is_empty()) {
        bracket_steps(store, (targs, tparams), steps);
    }
}

/// Plans what follows the name of a generic type or an instance in
/// brackets. Few types have it, so it is kept out of the way of the
/// rest.
#[inline(never)]
fn bracket_steps(
    store: &Store,
    (targs, tparams): (List<TypeId>, List<TypeId>),
    steps: &mut Vec<Step>,
) {
    let targs = targs.of(&store.types.pools().types);
    if targs.is_empty() {
        type_params_steps(store, tparams, steps);
        return;
    }
    let mut separator = "[";
    for &targ in targs {
        steps.extend([Step::Text(separator), Step::Type(Some(targ))]);
        separator = ", ";
    }
    steps.push(Step::Text("]"));
}

/// Plans a channel type: the element of `chan (<-chan T)` is in
/// parentheses.
fn chan_steps(store: &Store, chan: Chan, steps: &mut Vec<Step>) {
    let receives = |typ| {
        let dir = ChanDir::RecvOnly;
        matches!(store.types.get(typ), Type::Chan(Chan { dir: inner, .. }) if inner == dir)
    };
    let elem = Step::Type(Some(chan.elem));
    match chan.dir {
        ChanDir::SendRecv if receives(chan.elem) => {
            steps.extend([Step::Text("chan ("), elem, Step::Text(")")]);
        }
        ChanDir::SendRecv => steps.extend([Step::Text("chan "), elem]),
        ChanDir::SendOnly => steps.extend([Step::Text("chan<- "), elem]),
        ChanDir::RecvOnly => steps.extend([Step::Text("<-chan "), elem]),
    }
}

/// Plans a union: its terms between bars.
fn union_steps(store: &Store, terms: List<crate::types::Term>, steps: &mut Vec<Step>) {
    let terms = terms.of(&store.types.pools().terms);
    if terms.is_empty() {
        steps.push(Step::Text("<empty union>"));
    }
    for (index, term) in terms.iter().enumerate() {
        if index > 0 {
            steps.push(Step::Text(" | "));
        }
        if term.tilde {
            steps.push(Step::Text("~"));
        }
        steps.push(Step::Type(Some(term.typ)));
    }
}

/// Plans a type parameter: its name, and a comment when the name is
/// predeclared, so that `[int any]` does not read as the type `int`.
fn type_param_steps(store: &Store, obj: ObjId, steps: &mut Vec<Step>) {
    let Some(object) = store.objects.get(obj) else {
        return;
    };
    steps.push(Step::Name(object.name));
    let universe = store.universe.scope;
    if store.scopes.lookup(universe, object.name).is_some() {
        steps.push(Step::Text("/* type parameter */"));
    }
}

/// Plans an interface type.
fn interface_steps(store: &Store, typ: TypeId, interface: Interface, steps: &mut Vec<Step>) {
    if typ == store.universe.comparable_interface {
        steps.push(Step::Text("interface{comparable}"));
        return;
    }
    let pools = store.types.pools();
    let methods = interface.methods.of(&pools.objs);
    let embeddeds = interface.embeddeds.of(&pools.types);
    if interface.implicit {
        if let ([], [only]) = (methods, embeddeds) {
            steps.push(Step::Type(Some(*only)));
            return;
        }
        steps.push(Step::Text("/* implicit */ "));
    }
    steps.push(Step::Text("interface{"));
    let mut separator = "";
    for object in methods
        .iter()
        .filter_map(|&method| store.objects.get(method))
    {
        steps.extend([Step::Text(separator), Step::Name(object.name)]);
        if let Some(Type::Signature(at)) = object.typ.map(|typ| store.types.get(typ)) {
            signature_steps(store, store.types.signature(at), steps);
        }
        separator = "; ";
    }
    for &embedded in embeddeds {
        steps.extend([Step::Text(separator), Step::Type(Some(embedded))]);
        separator = "; ";
    }
    steps.push(Step::Text("}"));
}

/// Plans a list of type parameters in brackets.
pub fn type_params_steps(store: &Store, tparams: List<TypeId>, steps: &mut Vec<Step>) {
    steps.push(Step::Text("["));
    let mut separator = "";
    type_param_pieces(store, tparams, |piece| match piece {
        Piece::Param(param) => {
            steps.extend([Step::Text(separator), Step::Type(Some(param))]);
            separator = ", ";
        }
        Piece::Bound(bound) => steps.extend([Step::Text(" "), Step::Type(bound)]),
    });
    steps.push(Step::Text("]"));
}

/// Plans a parameter or result list in parentheses. With `variadic` the
/// last one is written `...T`.
fn tuple_steps(store: &Store, vars: &[ObjId], variadic: bool, steps: &mut Vec<Step>) {
    steps.push(Step::Text("("));
    let last = vars.len().wrapping_sub(1);
    let objects = vars.iter().filter_map(|&var| store.objects.get(var));
    for (index, object) in objects.enumerate() {
        if index > 0 {
            steps.push(Step::Text(", "));
        }
        if object.name != Name::EMPTY {
            steps.push(Step::Param(object.name));
        }
        let node = object.typ.map(|typ| store.types.get(typ));
        if !variadic || index != last {
            steps.push(Step::Type(object.typ));
        } else if let Some(Type::Slice(elem)) = node {
            steps.extend([Step::Text("..."), Step::Type(Some(elem))]);
        } else {
            steps.extend([Step::Type(object.typ), Step::Text("...")]);
        }
    }
    steps.push(Step::Text(")"));
}

/// Plans a function type without `func`: type parameters, parameters and
/// results.
pub fn signature_steps(store: &Store, signature: Signature, steps: &mut Vec<Step>) {
    if !signature.tparams.is_empty() {
        type_params_steps(store, signature.tparams, steps);
    }
    tuple_steps(
        store,
        store.types.vars(signature.params),
        signature.variadic,
        steps,
    );
    let results = store.types.vars(signature.results);
    if results.is_empty() {
        return;
    }
    steps.push(Step::Text(" "));
    // One result without a name is written without parentheses.
    let alone = if let [only] = *results {
        let var = store.objects.get(only);
        var.filter(|var| var.name == Name::EMPTY)
    } else {
        None
    };
    if let Some(var) = alone {
        steps.push(Step::Type(var.typ));
    } else {
        tuple_steps(store, results, false, steps);
    }
}
