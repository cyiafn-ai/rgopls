//! The text of a type: Go's `TypeString`, `WriteType` and
//! `WriteSignature`.
//!
//! Go's writer calls itself for each type inside a type. This one keeps
//! the work that is left on a stack of its own, because a type can be
//! nested as deep as a source file allows, which is deeper than a thread's
//! stack.

use gosyntax::literal::quote;

use crate::basic::Basic;
use crate::declare::path;
use crate::id::{List, ObjId, PkgId, TypeId};
use crate::names::Name;
use crate::nesting::Nesting;
use crate::store::Store;
use crate::tparams::{Piece, type_param_pieces};
use crate::types::{Chan, ChanDir, Interface, Signature, Struct, Type};

/// How the package of a type name is written, as Go's `Qualifier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qualifier {
    /// By its import path: Go's nil qualifier.
    Path,
    /// By its import path, and not at all for this package: Go's
    /// `RelativeTo`.
    RelativeTo(PkgId),
}

/// A piece of the work that is left.
#[derive(Clone, Copy)]
enum Step {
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
}

/// The steps the work has room for when a type is entered, so that the
/// work of most types is allocated once.
const STEPS: usize = 24;

/// Go's `typeWriter`.
struct Writer<'a> {
    /// Where the types are.
    store: &'a Store,
    /// Where the text goes.
    out: &'a mut String,
    /// How packages are written.
    qualifier: Qualifier,
    /// The types that are being written.
    path: Nesting,
    /// The work that is left, last piece first.
    todo: Vec<Step>,
}

/// The bytes a text starts with room for, which most types fit in.
pub const ROOM: usize = 64;

/// The text of `typ`, as Go's `TypeString`.
#[must_use]
pub fn type_string(store: &Store, typ: Option<TypeId>, qualifier: Qualifier) -> String {
    let mut out = String::with_capacity(ROOM);
    write_type(store, &mut out, typ, qualifier);
    out
}

/// Appends the text of `typ` to `out`, as Go's `WriteType`.
pub fn write_type(store: &Store, out: &mut String, typ: Option<TypeId>, qualifier: Qualifier) {
    run(store, out, qualifier, |writer| writer.step(Step::Type(typ)));
}

/// Appends the text of the function type `signature` to `out` without
/// `func`, as Go's `WriteSignature`.
pub fn write_signature(
    store: &Store,
    out: &mut String,
    signature: Signature,
    qualifier: Qualifier,
) {
    run(store, out, qualifier, |writer| {
        signature_steps(store, signature, &mut writer.todo);
    });
}

/// Appends the text of a list of type parameters to `out`, in brackets.
pub fn write_type_params(
    store: &Store,
    out: &mut String,
    tparams: List<TypeId>,
    qualifier: Qualifier,
) {
    run(store, out, qualifier, |writer| {
        type_params_steps(store, tparams, &mut writer.todo);
    });
}

/// Writes what `first` writes and plans.
fn run(store: &Store, out: &mut String, qualifier: Qualifier, first: impl FnOnce(&mut Writer<'_>)) {
    let mut writer = Writer {
        store,
        out,
        qualifier,
        path: Nesting::default(),
        todo: Vec::new(),
    };
    first(&mut writer);
    writer.todo.reverse();
    while let Some(step) = writer.todo.pop() {
        let mark = writer.todo.len();
        writer.step(step);
        if let Some(planned) = writer.todo.get_mut(mark..) {
            planned.reverse();
        }
    }
}

impl Writer<'_> {
    /// Does one piece of work. What it plans, it appends to the work in
    /// the order it is to be written.
    fn step(&mut self, step: Step) {
        match step {
            Step::Type(None) => self.out.push_str("<nil>"),
            Step::Type(Some(typ)) => self.enter(typ),
            Step::Leave => self.path.pop(),
            Step::Text(text) => self.out.push_str(text),
            Step::Name(name) => self.out.push_str(self.store.names.get(name)),
            Step::Tag(name) => {
                self.out.push(' ');
                self.out.push_str(&quote(self.store.names.get(name)));
            }
            Step::Int(number) => self.out.push_str(&number.to_string()),
            Step::TypeName(obj) => self.type_name(obj),
            Step::Fields(strukt, at) => self.fields(strukt, at),
        }
    }

    /// Writes `typ`, or that it is inside itself.
    fn enter(&mut self, typ: TypeId) {
        let node = self.store.types.get(typ);
        if let Type::Basic(basic) = node {
            // Nothing is inside a basic type: it is written at once, and
            // the text of one needs no memory but its own.
            if basic == Basic::UnsafePointer {
                self.type_name(self.store.universe.pointer);
            } else {
                self.out.push_str(basic.name());
            }
            return;
        }
        if self.path.has(typ) {
            self.out.push_str("<cycle to *");
            self.out.push_str(kind_name(node));
            self.out.push('>');
            return;
        }
        self.path.push(typ);
        self.todo.reserve(STEPS);
        type_steps(self.store, typ, node, &mut self.todo);
        self.todo.push(Step::Leave);
    }

    /// Writes the name of the type that `obj` declares, with its package.
    fn type_name(&mut self, obj: ObjId) {
        let Some(object) = self.store.objects.get(obj) else {
            return;
        };
        let prefix = object.pkg.map_or("", |pkg| match self.qualifier {
            Qualifier::RelativeTo(this) if this == pkg => "",
            Qualifier::RelativeTo(_) | Qualifier::Path => path(self.store, pkg),
        });
        if !prefix.is_empty() {
            self.out.push_str(prefix);
            self.out.push('.');
        }
        self.out.push_str(self.store.names.get(object.name));
    }

    /// Writes the field `at` of `strukt` and plans the rest, or writes
    /// the closing brace.
    fn fields(&mut self, strukt: Struct, at: usize) {
        let pools = self.store.types.pools();
        let field = strukt.fields.of(&pools.objs).get(at);
        let Some(object) = field.and_then(|&field| self.store.objects.get(field)) else {
            self.out.push('}');
            return;
        };
        if at > 0 {
            self.out.push_str("; ");
        }
        if !object.is_embedded() {
            self.out.push_str(self.store.names.get(object.name));
            self.out.push(' ');
        }
        self.todo.push(Step::Type(object.typ));
        let tag = strukt.tags().of(&pools.tags).get(at).copied();
        if let Some(tag) = tag.filter(|&tag| tag != Name::EMPTY) {
            self.todo.push(Step::Tag(tag));
        }
        self.todo.push(Step::Fields(strukt, at + 1));
    }
}

/// The name of Go's struct for the kind of `node`, as the text of a cycle
/// has it.
const fn kind_name(node: Type) -> &'static str {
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
/// plan: [`Writer::enter`] writes it.
fn type_steps(store: &Store, typ: TypeId, node: Type, steps: &mut Vec<Step>) {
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
fn type_params_steps(store: &Store, tparams: List<TypeId>, steps: &mut Vec<Step>) {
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
            steps.extend([Step::Name(object.name), Step::Text(" ")]);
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
fn signature_steps(store: &Store, signature: Signature, steps: &mut Vec<Step>) {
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
