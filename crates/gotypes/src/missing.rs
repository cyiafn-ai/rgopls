//! The method of an interface that a type does not have: Go's
//! `missingMethod`.

use crate::compare::{Compare, Env, In};
use crate::id::{ObjId, TypeId};
use crate::identical::same;
use crate::lookup::{Lookup, Wanted, find, method_in};
use crate::object::ObjKind;
use crate::store::Store;
use crate::typeset::Method;

/// Why a type does not have a method of an interface: the states of
/// Go's `missingMethod`, which decide what its error says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The type has nothing of that name.
    NotFound,
    /// The type has this method, whose name differs in case.
    WrongName(ObjId),
    /// The type has this method of the same name, which is not exported
    /// and of another package.
    Unexported(ObjId),
    /// The type has this method, whose type differs.
    WrongType(ObjId),
    /// The name selects more than one field or method.
    Ambiguous,
    /// The method has a pointer receiver and the type is no pointer.
    PointerReceiver,
    /// The type has a field of that name.
    Field,
}

/// A method of an interface that a type does not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missing {
    /// The method of the interface.
    pub method: ObjId,
    /// What the type has instead.
    pub why: Why,
}

impl Missing {
    /// Whether the type has the method with another type or another
    /// receiver: the second result of Go's `MissingMethod`.
    #[must_use]
    pub const fn wrong_type(&self) -> bool {
        matches!(self.why, Why::WrongType(_) | Why::PointerReceiver)
    }
}

/// What decides whether a method that a type has is the method that
/// an interface asks for: the `equivalent` of Go's `missingMethod`.
pub trait Judge<'s> {
    /// The state of the question that is being asked.
    fn cx(&mut self) -> &mut Compare<'s>;

    /// Whether the type of the function `have` is what the type of
    /// `method` asks for.
    fn alike(&mut self, have: Method, method: Method) -> bool;
}

/// The type of a method as it is read where the method is.
fn typ_in(store: &Store, method: Method) -> Option<In> {
    let typ = store.objects.get(method.obj)?.typ?;
    Some(In {
        typ,
        env: method.env,
    })
}

/// The types of two methods are to be identical.
impl<'s> Judge<'s> for Compare<'s> {
    fn cx(&mut self) -> &mut Self {
        self
    }

    fn alike(&mut self, have: Method, method: Method) -> bool {
        let store = self.store();
        same(self, typ_in(store, have), typ_in(store, method))
    }
}

/// The function `have`, read in an environment, if its type is not the
/// type of `method`.
fn differs<'s, J: Judge<'s>>(judge: &mut J, have: Method, method: Method) -> Option<Why> {
    (!judge.alike(have, method)).then_some(Why::WrongType(have.obj))
}

/// What the type `v`, which is no interface, has in place of `method`.
/// With `pointer` the question is asked of a pointer to `v`, whose
/// methods are those of an addressable `v`.
fn lacks<'s, J: Judge<'s>>(
    judge: &mut J,
    (v, pointer): (TypeId, bool),
    method: Method,
) -> Option<Why> {
    let cx = judge.cx();
    let store = cx.store();
    let wanted = store.objects.get(method.obj)?;
    let is_func = |obj: ObjId| {
        let object = store.objects.get(obj);
        object.filter(|object| matches!(object.kind, ObjKind::Func { .. }))
    };
    match find(cx, v, pointer, &Wanted::of(store, wanted, false)) {
        Lookup::Found { obj, .. } => {
            if is_func(obj).is_none() {
                return Some(Why::Field);
            }
            let have = Method {
                obj,
                env: Env::NONE,
            };
            differs(judge, have, method)
        }
        Lookup::Ambiguous(_) => Some(Why::Ambiguous),
        Lookup::NeedsPointer => Some(Why::PointerReceiver),
        Lookup::Missing => {
            // A method whose name differs in case only, or that another
            // package does not export.
            let folded = find(cx, v, pointer, &Wanted::of(store, wanted, true));
            let Lookup::Found { obj, .. } = folded else {
                return Some(Why::NotFound);
            };
            Some(match is_func(obj) {
                Some(found) if found.name == wanted.name => Why::Unexported(obj),
                Some(_) => Why::WrongName(obj),
                None => Why::NotFound,
            })
        }
    }
}

/// Go's `missingMethod`, for a question that is being asked. `judge`
/// says whether a method that `v` has is the one that is asked for.
pub fn missing<'s, J: Judge<'s>>(
    judge: &mut J,
    v: TypeId,
    iface: TypeId,
    fixed: bool,
) -> Option<Missing> {
    let cx = judge.cx();
    let store = cx.store();
    let Some((wanted, env)) = cx.interface(In::plain(iface)) else {
        // Go takes the type for an interface without looking.
        cx.fail();
        return None;
    };
    let methods = cx.interface_set(wanted, env);
    // Go does not look at the type when the interface has no method.
    if methods.methods.is_empty() {
        return None;
    }
    let own = cx.interface(In::plain(v));
    let own = own.map(|(own, env)| cx.interface_set(own, env));
    for &method in &methods.methods {
        let why = if let Some(own) = &own {
            let wanted = Wanted::of(store, store.objects.get(method.obj)?, false);
            match method_in(store, &own.methods, &wanted) {
                Some((_, have)) => differs(judge, have, method),
                None => fixed.then_some(Why::NotFound),
            }
        } else {
            lacks(judge, (v, false), method)
        };
        if let Some(why) = why {
            return Some(Missing {
                method: method.obj,
                why,
            });
        }
    }
    None
}

/// The first method of the interface `iface` that the type `v` does
/// not have, as Go's `MissingMethod`, and why not.
///
/// Where `v` is an interface too, a method that it does not have at
/// all is missing only if `fixed`, Go's `static`: without it `v` is the
/// type of a value that may have the method.
#[must_use]
pub fn missing_method(store: &Store, v: TypeId, iface: TypeId, fixed: bool) -> Option<Missing> {
    missing(&mut Compare::new(store), v, iface, fixed)
}

/// Whether a pointer to the type `base`, which is no interface, has
/// every method of `methods` with its type, as Go's `missingMethod`
/// finds for `NewPointer(base)`, without a pointer type in a store
/// that is shared.
pub fn pointer_has(cx: &mut Compare<'_>, base: TypeId, methods: &[Method]) -> bool {
    methods
        .iter()
        .all(|&method| lacks(cx, (base, true), method).is_none())
}
