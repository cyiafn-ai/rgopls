//! The name of an object within its package: `objectpath.For` of
//! x/tools.
//!
//! gopls finds the uses of an object in other packages by this name,
//! because every package that is checked has objects of its own for
//! what it imports. A path starts at a name of the package scope and
//! goes on through types and their parts: `T.UF0` is the first field
//! of the struct under the type `T`. An object that can be reached
//! two ways has the path that Go's walk finds first.

mod decode;

use std::collections::HashSet;
use std::ops::ControlFlow;

use gotypes::{
    ObjId, ObjKind, Object, PkgId, ScopeId, Store, Type, TypeId, VarKind, type_set, unalias, under,
};

/// What the walk cannot do as Go does yet: the methods and parts of
/// an instance of a generic type are objects that Go makes when they
/// are asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unbuilt;

/// What the walk comes to next.
#[derive(Clone, Copy, Debug)]
enum What {
    /// A type, or none where an object has none.
    Type(Option<TypeId>),
    /// A field, a parameter, a result, a method of a defined type or
    /// the name of a type parameter.
    Object(ObjId),
    /// A method of an interface, which the walk takes once.
    Method(ObjId),
}

impl What {
    /// The object the step leads to, if it leads to one.
    const fn object(self) -> Option<ObjId> {
        match self {
            Self::Type(_) => None,
            Self::Object(obj) | Self::Method(obj) => Some(obj),
        }
    }
}

/// A step of the walk that is still to take.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// How much of the path stands before the step.
    prefix: usize,
    /// The letter of the step.
    op: char,
    /// The number after the letter, for a step that has one.
    index: Option<usize>,
    /// Where the step leads.
    what: What,
}

/// Go's `traversal`: a walk of everything that can be reached from
/// the scope of a package, in search of one object.
struct Walk<'s> {
    /// The types and objects.
    store: &'s Store,
    /// The package of the object.
    pkg: PkgId,
    /// The object.
    target: ObjId,
    /// The path to where the walk is.
    path: String,
    /// The steps to take, the next one last.
    todo: Vec<Step>,
    /// The interface methods and the names of type parameters that
    /// the walk has been at.
    seen: HashSet<ObjId>,
}

impl Walk<'_> {
    /// Notes the steps `steps` from where the walk is, to take them in
    /// their order before any step noted earlier.
    fn note<Steps: IntoIterator<Item = (char, Option<usize>, What)>>(&mut self, steps: Steps) {
        let prefix = self.path.len();
        let from = self.todo.len();
        let step = |(op, index, what)| Step {
            prefix,
            op,
            index,
            what,
        };
        self.todo.extend(steps.into_iter().map(step));
        if let Some(noted) = self.todo.get_mut(from..) {
            noted.reverse();
        }
    }

    /// A step for each of `items` in their order, numbered from 0.
    fn each<T: Copy, W: Fn(T) -> What>(
        op: char,
        items: &[T],
        what: W,
    ) -> impl Iterator<Item = (char, Option<usize>, What)> {
        let numbered = items.iter().enumerate();
        numbered.map(move |(index, item)| (op, Some(index), what(*item)))
    }

    /// The type parameters `list`, each by the letter `op`.
    fn tparams(
        &self,
        op: char,
        list: gotypes::List<TypeId>,
    ) -> impl Iterator<Item = (char, Option<usize>, What)> + use<> {
        let list = list.of(&self.store.types.pools().types).to_vec();
        list.into_iter()
            .enumerate()
            .map(move |(index, typ)| (op, Some(index), What::Type(Some(typ))))
    }

    /// Whether the object `obj` is of another package than the one
    /// the walk is in: one of the universe is not.
    fn foreign(&self, obj: ObjId) -> bool {
        let pkg = self.store.objects.get(obj).and_then(|object| object.pkg);
        pkg.is_some_and(|pkg| pkg != self.pkg)
    }

    /// Notes what the type `typ` leads to: Go's `visitType`.
    fn visit(&mut self, typ: TypeId) -> Result<(), Unbuilt> {
        let types = &self.store.types;
        let objs = &types.pools().objs;
        let plain = |op, typ| (op, None, What::Type(Some(typ)));
        match types.get(typ) {
            Type::Basic(_) | Type::Named(_) | Type::Union(_) => {}
            Type::Alias(at) => {
                let rhs = types.alias(at).and_then(|alias| alias.rhs);
                self.note([('a', None, What::Type(rhs))]);
            }
            Type::Pointer(elem) | Type::Slice(elem) => self.note([plain('E', elem)]),
            Type::Array(array) => self.note([plain('E', array.elem)]),
            Type::Chan(chan) => self.note([plain('E', chan.elem)]),
            Type::Map(map) => self.note([plain('K', map.key), plain('E', map.elem)]),
            Type::Signature(at) => {
                let signature = types.signature(at);
                let receiver = self.tparams('r', signature.rparams);
                let own = self.tparams('T', signature.tparams);
                let lists = [('P', signature.params), ('R', signature.results)];
                let lists = lists.map(|(op, list)| (op, None, What::Type(list)));
                self.note(receiver.chain(own).chain(lists));
            }
            Type::Struct(fields) => {
                self.note(Self::each('F', fields.fields.of(objs), What::Object));
            }
            Type::Tuple(vars) => self.note(Self::each('A', vars.of(objs), What::Object)),
            Type::Interface(_) => {
                let set = type_set(self.store, typ).ok_or(Unbuilt)?;
                let methods: Vec<ObjId> = set.methods.iter().map(|method| method.obj).collect();
                self.note(Self::each('M', &methods, What::Method));
            }
            Type::TypeParam(param) => {
                if !self.foreign(param.obj) && self.seen.insert(param.obj) {
                    let name = ('O', None, What::Object(param.obj));
                    self.note([name, ('C', None, What::Type(param.bound))]);
                }
            }
        }
        Ok(())
    }

    /// Whether the walk leaves the step to `what` out: a method of
    /// another package, which came with an embedded interface, and a
    /// method of an interface that the walk has been at, which has
    /// its path.
    fn skips(&mut self, what: What) -> bool {
        match what {
            What::Method(obj) => self.foreign(obj) || !self.seen.insert(obj),
            What::Type(_) | What::Object(_) => false,
        }
    }

    /// Takes the noted steps and those they lead to, and says whether
    /// the walk came to the object. The path then names it.
    fn search(&mut self) -> Result<bool, Unbuilt> {
        while let Some(step) = self.todo.pop() {
            if self.skips(step.what) {
                continue;
            }
            self.path.truncate(step.prefix);
            self.path.push(step.op);
            if let Some(index) = step.index {
                self.path.push_str(&index.to_string());
            }
            if step.what.object() == Some(self.target) {
                return Ok(true);
            }
            let typ = match step.what {
                What::Type(typ) => typ,
                What::Object(obj) | What::Method(obj) => {
                    self.path.push('.');
                    self.store.objects.get(obj).and_then(|object| object.typ)
                }
            };
            if let Some(typ) = typ {
                self.visit(typ)?;
            }
        }
        Ok(false)
    }

    /// The first half of Go's `traverse` for the type name `obj`: its
    /// type parameters and what it stands for.
    fn type_name(&mut self, typ: TypeId) -> Result<bool, Unbuilt> {
        let types = &self.store.types;
        self.path.push('.');
        let kind = types.get(typ);
        if let Type::Alias(at) = kind
            && let Some(alias) = types.alias(at)
        {
            let rhs = ('a', None, What::Type(alias.rhs));
            let params = self.tparams('T', alias.tparams);
            self.note(params.chain([rhs]));
        }
        if let Type::Named(at) = kind
            && let Some(named) = types.named_at(at)
        {
            let below = ('U', None, What::Type(under(self.store, typ)));
            let params = self.tparams('T', named.tparams);
            self.note(params.chain([below]));
        }
        self.search()
    }

    /// The second half of Go's `traverse` for the type name `obj`: the
    /// methods of the defined type it names.
    fn methods(&mut self, typ: TypeId) -> Result<bool, Unbuilt> {
        let types = &self.store.types;
        let Type::Named(at) = types.get(unalias(self.store, typ)) else {
            return Ok(false);
        };
        let Some(named) = types.named_at(at) else {
            return Ok(false);
        };
        if named.inst.is_some() {
            return Err(Unbuilt);
        }
        self.path.push('.');
        let methods = named.methods.of(&types.pools().objs);
        self.note(Self::each('M', methods, What::Object));
        self.search()
    }

    /// Go's `traverse`: the path of the object, if the walk comes to
    /// it from an object of the package scope. `scope` has those in
    /// the order of their names.
    fn traverse(&mut self, scope: &[(&str, &Object)]) -> Result<Option<String>, Unbuilt> {
        let is_type =
            |object: &Object| matches!(object.kind, ObjKind::TypeName).then_some(object.typ?);
        // Type names first: with aliases they give the best paths,
        // because other objects can lead to types and not the reverse.
        for &(name, object) in scope {
            let Some(typ) = is_type(object) else {
                continue;
            };
            self.path.clear();
            self.path.push_str(name);
            if self.type_name(typ)? {
                return Ok(Some(self.path.clone()));
            }
        }
        for &(name, object) in scope {
            self.path.clear();
            self.path.push_str(name);
            let found = if let Some(typ) = is_type(object) {
                self.methods(typ)?
            } else if self.store.names.is_exported(object.name) {
                self.note([('.', None, What::Type(object.typ))]);
                self.search()?
            } else {
                false
            };
            if found {
                return Ok(Some(self.path.clone()));
            }
        }
        Ok(None)
    }
}

/// Go's `concreteMethod`: the path of the method `meth` with the
/// receiver `recv` by the name of its type, if that is a defined type
/// that declares the method. A defined interface declares none.
fn concrete_method(store: &Store, meth: ObjId, recv: ObjId) -> Result<Option<String>, Unbuilt> {
    let types = &store.types;
    let Some(typ) = store.objects.get(recv).and_then(|recv| recv.typ) else {
        return Ok(None);
    };
    let mut base = unalias(store, typ);
    if let Type::Pointer(elem) = types.get(base) {
        base = unalias(store, elem);
    }
    let Type::Named(at) = types.get(base) else {
        return Ok(None);
    };
    let Some(mut named) = types.named_at(at) else {
        return Ok(None);
    };
    // The receiver of a method of a generic type is an instance, whose
    // method at the index of `meth` is `meth` itself, which Go finds
    // among the methods of the generic type.
    if let Some(inst) = named.inst {
        let orig = store.instances.get(inst).map(|inst| types.get(inst.orig));
        let Some(Type::Named(orig)) = orig else {
            return Err(Unbuilt);
        };
        named = types.named_at(orig).ok_or(Unbuilt)?;
    }
    let methods = named.methods.of(&types.pools().objs);
    let index = methods.iter().position(|method| *method == meth);
    let name = store.objects.get(named.obj).map(|obj| obj.name);
    Ok(index
        .zip(name)
        .map(|(index, name)| format!("{}.M{index}", store.names.get(name))))
}

/// What Go says of the object `obj` of the package scope `scope`
/// before it walks: its path or that it has none, or to go on and
/// walk.
fn at_once(
    store: &Store,
    scope: ScopeId,
    obj: ObjId,
) -> Result<ControlFlow<Option<String>>, Unbuilt> {
    let done = |path| Ok(ControlFlow::Break(path));
    let Some(object) = store.objects.get(obj) else {
        return done(None);
    };
    let name = store.names.get(object.name);
    if store.scopes.lookup(scope, object.name) == Some(obj) {
        let exported = store.names.is_exported(object.name);
        let named = matches!(object.kind, ObjKind::TypeName) || exported;
        return done(named.then(|| name.to_owned()));
    }
    match object.kind {
        ObjKind::TypeName => {
            let typ = object.typ.map(|typ| store.types.get(unalias(store, typ)));
            if !matches!(typ, Some(Type::TypeParam(_))) {
                return done(None);
            }
        }
        ObjKind::Var { kind, origin, .. } => {
            // The walk comes to no part of an instance.
            if kind == VarKind::Local || origin.is_some() {
                return done(None);
            }
        }
        ObjKind::Func { origin, .. } => {
            let signature = object.typ.map(|typ| store.types.get(typ));
            let Some(Type::Signature(at)) = signature else {
                return done(None);
            };
            let Some(recv) = store.types.signature(at).recv else {
                return done(None);
            };
            // Nor to a method of one.
            if origin.is_some() {
                return done(None);
            }
            if let Some(path) = concrete_method(store, obj, recv)? {
                return done(Some(path));
            }
        }
        ObjKind::PkgName { .. }
        | ObjKind::Const(_)
        | ObjKind::Label { .. }
        | ObjKind::Builtin(_)
        | ObjKind::Nil => return done(None),
    }
    Ok(ControlFlow::Continue(()))
}

pub use self::decode::object;

/// The path of the object `obj` in its package: Go's
/// `objectpath.For`.
///
/// Nothing for an object that has none: a local one, one of the
/// universe, the name of an imported package, a label, and an object
/// of the package scope that is not exported and no type.
///
/// # Errors
///
/// [`Unbuilt`] for an object made for an instance of a generic type,
/// and where the walk comes to the methods of an instance.
pub fn of(store: &Store, obj: ObjId) -> Result<Option<String>, Unbuilt> {
    let pkg = store.objects.get(obj).and_then(|object| object.pkg);
    let scope = pkg.and_then(|pkg| Some((pkg, store.packages.get(pkg)?.scope)));
    let Some((pkg, scope)) = scope else {
        return Ok(None);
    };
    if let ControlFlow::Break(path) = at_once(store, scope, obj)? {
        return Ok(path);
    }
    let name = |obj| {
        let object = store.objects.get(obj)?;
        Some((store.names.get(object.name), object))
    };
    let mut scope: Vec<(&str, &Object)> = store.scopes.objects(scope).filter_map(name).collect();
    scope.sort_unstable_by_key(|(name, _)| *name);
    let mut walk = Walk {
        store,
        pkg,
        target: obj,
        path: String::new(),
        todo: Vec::new(),
        seen: HashSet::new(),
    };
    walk.traverse(&scope)
}

#[cfg(test)]
mod tests;
