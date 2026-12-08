//! The type set of an interface: Go's `typeset.go`.

use std::borrow::Cow;

use crate::compare::{Compare, Env, In};
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::identical::same;
use crate::ids::{distinct, order, unordered};
use crate::nesting::Nesting;
use crate::predicates::comparable_type;
use crate::store::Store;
use crate::terms::{Terms, Typed, intersect, union};
use crate::types::{Term, Type};

/// The type set of an interface that is being computed.
pub static TOP: TypeSet = TypeSet::TOP;

/// Go's `maxTermCount`: a union of more terms is left out of a type set.
const MOST_TERMS: usize = 100;

/// A method of a type set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Method {
    /// The function.
    pub obj: ObjId,
    /// Where its type is read.
    pub env: Env,
}

/// The types that implement an interface: those of its terms that have
/// its methods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeSet {
    /// Every method, the embedded ones too, in the order of Go's `Id`.
    pub methods: Vec<Method>,
    /// The types the set is limited to.
    pub terms: Terms,
    /// Whether only comparable types are in the set. Then `terms` is
    /// every type.
    pub comparable: bool,
    /// Whether Go panics when it computes this set: a type parameter is
    /// embedded, or two methods cannot be ordered.
    pub broken: bool,
}

impl TypeSet {
    /// The type set of the interface that is being computed, as Go has
    /// it meanwhile: every type.
    pub const TOP: Self = Self::all(false);

    /// The type set of `comparable`.
    pub const COMPARABLE: Self = Self::all(true);

    /// Every type, or every comparable type.
    const fn all(comparable: bool) -> Self {
        Self {
            methods: Vec::new(),
            terms: Terms::All,
            comparable,
            broken: false,
        }
    }

    /// Whether no type is in the set, as Go's `IsEmpty`.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether the set is limited by methods only, as Go's
    /// `IsMethodSet`.
    #[must_use]
    pub const fn is_method_set(&self) -> bool {
        !self.comparable && self.terms.is_all()
    }

    /// Whether every type is in the set, as Go's `IsAll`.
    #[must_use]
    pub const fn is_all(&self) -> bool {
        self.is_method_set() && self.methods.is_empty()
    }
}

/// What an embedded element adds to a type set.
struct Element {
    terms: Terms,
    comparable: bool,
}

/// The terms that the term `term` of a union read as `at` adds. None
/// for a term that Go leaves out.
fn union_term(cx: &mut Compare<'_>, at: In, term: Term) -> Option<Terms> {
    let typ = at.inner(term.typ);
    if let Some((interface, env)) = cx.interface(typ) {
        if cx.is_type_param(typ) {
            cx.fail();
            return None;
        }
        return Some(cx.interface_set(interface, env).terms.clone());
    }
    let under = cx.under(typ);
    if under.is_some_and(|under| !cx.is_valid(under)) {
        return None;
    }
    if term.tilde && !same(cx, Some(typ), under) {
        return Some(Terms::NONE);
    }
    let term = Typed {
        tilde: term.tilde,
        at: typ,
    };
    Some(Terms::Of(vec![term]))
}

/// The type set of a union, as Go's `computeUnionTypeSet`. None for a
/// union of too many terms.
pub fn union_set(cx: &mut Compare<'_>, at: In) -> Option<Terms> {
    let store = cx.store();
    let Type::Union(list) = store.types.get(at.typ) else {
        return Some(Terms::NONE);
    };
    let mut all = Terms::NONE;
    for &term in list.of(&store.types.pools().terms) {
        if let Some(terms) = union_term(cx, at, term) {
            all = union(cx, &all, &terms);
        }
        if all.terms().len() > MOST_TERMS {
            return None;
        }
    }
    Some(all)
}

/// What the embedded type `typ` adds, and the methods it brings. None
/// for one that Go leaves out.
fn element(cx: &mut Compare<'_>, typ: In, methods: &mut Vec<Method>) -> Option<Element> {
    if let Some((interface, env)) = cx.interface(typ) {
        if cx.is_type_param(typ) {
            cx.fail();
            return None;
        }
        let set = cx.interface_set(interface, env);
        methods.extend_from_slice(&set.methods);
        return Some(Element {
            terms: set.terms.clone(),
            comparable: set.comparable,
        });
    }
    let under = cx.under(typ);
    let node = under.map(|under| cx.store().types.get(under.typ));
    let terms = if let (Some(Type::Union(_)), Some(under)) = (node, under) {
        union_set(cx, under)?
    } else if under.is_none_or(|under| cx.is_valid(under)) {
        Terms::Of(vec![Typed {
            tilde: false,
            at: typ,
        }])
    } else {
        return None;
    };
    Some(Element {
        terms,
        comparable: false,
    })
}

/// Narrows `terms` to those of `element` too, as Go's
/// `intersectTermLists`: of types that must be comparable only the
/// comparable terms stay.
fn narrow(
    cx: &mut Compare<'_>,
    terms: &Terms,
    comparable: bool,
    element: &Element,
) -> (Terms, bool) {
    let mut terms = intersect(cx, terms, &element.terms);
    let comparable = comparable || element.comparable;
    if let Terms::Of(list) = &mut terms
        && comparable
    {
        list.retain(|term| comparable_type(cx, term.at, false, &mut Nesting::default()));
        return (terms, false);
    }
    (terms, comparable)
}

/// Computes the type set of an interface read in `env`, as Go's
/// `computeInterfaceTypeSet`.
pub fn compute(cx: &mut Compare<'_>, at: IfaceRef, env: Env) -> TypeSet {
    let store = cx.store();
    let interface = store.types.interface(at);
    let pools = store.types.pools();
    let own = interface.methods.of(&pools.objs);
    let mut methods: Vec<Method> = own.iter().map(|&obj| Method { obj, env }).collect();
    let mut terms = Terms::All;
    let mut comparable = false;
    for &typ in interface.embeddeds.of(&pools.types) {
        if let Some(element) = element(cx, In { typ, env }, &mut methods) {
            (terms, comparable) = narrow(cx, &terms, comparable, &element);
        }
    }
    distinct(store, &mut methods, |method| method.obj);
    methods.sort_by(|a, b| order(store, a.obj, b.obj));
    let broken = unordered(store, &methods, |method| method.obj);
    TypeSet {
        methods,
        terms,
        comparable,
        broken,
    }
}

/// The type set of the interface type `interface`, computed once and
/// kept. None for a type that is no interface.
#[must_use]
pub fn type_set(store: &Store, interface: TypeId) -> Option<&TypeSet> {
    let Type::Interface(at) = store.types.get(interface) else {
        return None;
    };
    match Compare::new(store).interface_set(at, Env::NONE) {
        Cow::Borrowed(set) => Some(set),
        Cow::Owned(_) => None,
    }
}
