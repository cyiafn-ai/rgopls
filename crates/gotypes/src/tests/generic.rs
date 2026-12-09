//! The words of the recorder that make instances, and what it observes
//! of one.

use super::machine::{Item, Machine, Word};
use super::sets::set_text;
use crate::compare::{Compare, Env, In};
use crate::{
    ObjId, ObjKind, Qualifier, Type, TypeId, expand_method, instance_of, instantiate, num_methods,
    object_string, type_params, type_string, unalias, under,
};

/// Runs `keep`, `load`, `method` or `inst`. `None` where Go panics.
pub fn word(machine: &mut Machine, name: &str, word: &Word<'_>) -> Option<Item> {
    match name {
        "keep" => {
            let top = machine.stack.pop()?;
            machine.kept.insert(word.count(1)?, top);
            Some(top)
        }
        "load" => machine.kept.get(&word.count(1)?).copied(),
        "method" => {
            // The defined type on top makes its method and stays.
            let typ = machine.some_type()?;
            let index = u32::try_from(word.count(1)?).ok()?;
            let plain = unalias(&machine.store, typ);
            expand_method(&mut machine.store, plain, index)?;
            Some(Item::Type(Some(typ)))
        }
        _ => {
            let targs = machine.types(word.count(1)?)?;
            let orig = machine.some_type()?;
            let ctxt = *machine.ctxts.get(word.count(2)?)?;
            let made = instantiate(&mut machine.store, ctxt, orig, &targs);
            made.map(|made| Item::Type(Some(made)))
        }
    }
}

/// Whether Go panics when it asks for the underlying type of `typ`: an
/// instance that could not be expanded.
pub fn fails(machine: &Machine, typ: TypeId) -> bool {
    let typ = unalias(&machine.store, typ);
    instance_of(&machine.store, typ).is_some_and(|instance| instance.failed)
}

struct Deep<'a> {
    machine: &'a Machine,
    out: String,
    broken: bool,
}

impl Deep<'_> {
    fn relative(&self) -> Qualifier {
        let [first, ..] = self.machine.pkgs;
        Qualifier::RelativeTo(first)
    }

    fn typ(&self, typ: Option<TypeId>) -> String {
        type_string(&self.machine.store, typ, self.relative())
    }

    /// Writes an object, and the one it was copied from.
    fn object(&mut self, obj: ObjId) {
        let store = &self.machine.store;
        let origin = store.objects.get(obj).and_then(|object| {
            if let ObjKind::Var { origin, .. } | ObjKind::Func { origin, .. } = object.kind {
                origin
            } else {
                None
            }
        });
        self.out.push_str(" {");
        self.out
            .push_str(&object_string(store, obj, self.relative()));
        if let Some(recv) = self.receiver(obj) {
            self.out.push_str(" recv=");
            self.out.push_str(&recv);
        }
        if let Some(origin) = origin {
            self.out.push_str(" from ");
            self.out
                .push_str(&object_string(store, origin, self.relative()));
        }
        self.out.push('}');
    }

    /// The type of the receiver of the function `obj`, as text.
    fn receiver(&self, obj: ObjId) -> Option<String> {
        let store = &self.machine.store;
        let object = store.objects.get(obj)?;
        if !matches!(object.kind, ObjKind::Func { .. }) {
            return None;
        }
        let Type::Signature(at) = store.types.get(object.typ?) else {
            return None;
        };
        let recv = store.objects.get(store.types.signature(at).recv?)?;
        Some(self.typ(recv.typ))
    }

    /// The type on the way into `at`: what is under a defined type, the
    /// element of a pointer or a slice, the first field of a struct.
    fn inside(&mut self, at: TypeId) -> Option<TypeId> {
        let store = &self.machine.store;
        let node = store.types.get(at);
        if let Type::Pointer(elem) | Type::Slice(elem) = node {
            Some(elem)
        } else if let Type::Struct(strukt) = node {
            let first = strukt.fields.of(&store.types.pools().objs).first();
            let &first = first?;
            store.objects.get(first)?.typ
        } else if matches!(node, Type::Named(_)) {
            let cx = Compare::new(store);
            let under = cx.under(In::plain(at));
            self.broken |= cx.broken();
            under.map(|under| under.typ)
        } else {
            None
        }
    }

    /// How many defined types are on the way from `typ` back to itself,
    /// as the recorder counts them.
    fn back(&mut self, typ: TypeId) -> i32 {
        let (mut at, mut hops) = (typ, 0);
        while hops < 6 {
            let named = self.machine.store.types.defined(at).is_some();
            if named && hops > 0 && at == typ {
                return hops;
            }
            hops += i32::from(named);
            let Some(next) = self.inside(at) else {
                return -1;
            };
            at = next;
        }
        -1
    }

    fn objects(&mut self, objs: &[ObjId]) {
        for &obj in objs {
            self.object(obj);
        }
    }

    /// Writes a type and the objects it is made of.
    fn deep(&mut self, typ: Option<TypeId>) {
        let store = &self.machine.store;
        let text = self.typ(typ);
        self.out.push_str(" is=");
        self.out.push_str(&text);
        let pools = store.types.pools();
        match typ.map(|typ| store.types.get(typ)) {
            Some(Type::Struct(strukt)) => self.objects(strukt.fields.of(&pools.objs)),
            Some(Type::Interface(at)) => {
                self.objects(store.types.interface(at).methods.of(&pools.objs));
                let mut cx = Compare::new(store);
                let set = cx.interface_set(at, Env::NONE);
                self.out.push_str(" set=");
                self.out.push_str(&set_text(self.machine, &set));
                self.broken |= cx.broken();
            }
            Some(Type::Signature(at)) => {
                let signature = store.types.signature(at);
                self.objects(signature.recv.as_slice());
                self.objects(store.types.vars(signature.params));
                self.objects(store.types.vars(signature.results));
            }
            Some(Type::Tuple(vars)) => self.objects(vars.of(&pools.objs)),
            _ => {}
        }
    }
}

/// The answer of a `meth` record: the methods of the defined type
/// `typ`, the last one first, each made as Go's `Method` makes it.
/// `None` where Go panics.
pub fn of_meth(machine: &mut Machine, typ: TypeId) -> Option<String> {
    let typ = unalias(&machine.store, typ);
    let count = u32::try_from(num_methods(&machine.store, typ)).ok()?;
    let mut made = |index| {
        let method = expand_method(&mut machine.store, typ, index)?;
        // Asked again, a method is the one it was.
        let again = expand_method(&mut machine.store, typ, index) == Some(method);
        Some((method, again))
    };
    let methods: Vec<(ObjId, bool)> = (0..count).rev().map(&mut made).collect::<Option<_>>()?;
    let mut deep = Deep {
        machine,
        out: format!("n={count}"),
        broken: false,
    };
    let store = &machine.store;
    for (method, again) in methods {
        deep.object(method);
        let Type::Signature(at) = store.types.get(store.objects.get(method)?.typ?) else {
            return None;
        };
        let signature = store.types.signature(at);
        deep.objects(signature.recv.as_slice());
        let (rparams, tparams) = (signature.rparams.len(), signature.tparams.len());
        let counts = format!(" rparams={rparams} tparams={tparams}");
        deep.out.push_str(&counts);
        deep.objects(store.types.vars(signature.params));
        deep.objects(store.types.vars(signature.results));
        let again = format!(" again={again}");
        deep.out.push_str(&again);
    }
    Some(deep.out)
}

/// The answer of an `inst` record. `None` where Go panics.
pub fn of_inst(machine: &Machine, typ: TypeId) -> Option<String> {
    let store = &machine.store;
    let mut deep = Deep {
        machine,
        out: String::new(),
        broken: fails(machine, typ),
    };
    deep.out = deep.typ(Some(typ));
    if let Type::Alias(at) = store.types.get(typ) {
        let alias = store.types.alias(at)?;
        let of = deep.typ(Some(alias.orig.unwrap_or(typ)));
        let (args, params) = (alias.targs.len(), alias.tparams.len());
        let rhs = deep.typ(Some(alias.rhs));
        let made = format!(" of={of} args={args} params={params} rhs={rhs}");
        deep.out.push_str(&made);
        deep.deep(Some(unalias(store, typ)));
    } else if store.types.defined(typ).is_some() {
        let instance = instance_of(store, typ);
        let of = deep.typ(Some(instance.map_or(typ, |instance| instance.orig)));
        let args = instance.map_or(0, |instance| instance.targs.len());
        let params = type_params(store, typ).len();
        let made = format!(" of={of} args={args} params={params}");
        deep.out.push_str(&made);
        deep.deep(under(store, typ));
        let back = format!(" back={}", deep.back(typ));
        deep.out.push_str(&back);
    } else {
        deep.deep(Some(typ));
    }
    // A context gives the instance it has for the same type arguments.
    if let Some(&Item::Type(Some(below))) = machine.stack.last() {
        deep.out.push_str(if below == typ {
            " one=true"
        } else {
            " one=false"
        });
    }
    (!deep.broken).then_some(deep.out)
}
