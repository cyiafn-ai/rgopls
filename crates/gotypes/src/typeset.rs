//! The type set of an interface: Go's `typeset.go`.

use std::borrow::Cow;
use std::sync::OnceLock;

use crate::compare::{Compare, Env, In};
use crate::id::{IfaceRef, ObjId, TypeId};
use crate::identical::same;
use crate::ids::{Ids, order, unordered};
use crate::nesting::Nesting;
use crate::predicates::comparable_type;
use crate::store::Store;
use crate::terms::{Terms, Typed, intersect, union};
use crate::types::{Places, Term, Type};
use crate::under::unalias;
use crate::watch::Found;

/// The type set of an interface that is being computed.
pub static TOP: TypeSet = TypeSet::TOP;

/// How many type sets may be computed inside each other. Go has no
/// limit and runs out of stack, or never ends.
const DEEPEST: usize = 100;

/// Whether a type set computed inside `depth` others is too deep, which
/// is noted as a panic of Go.
pub fn too_deep(cx: &Compare<'_>, depth: usize) -> bool {
    let deep = depth >= DEEPEST;
    if deep {
        cx.fail();
    }
    deep
}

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

/// The methods of a type set while they are gathered, the first of
/// each id: the `addMethod` of Go's `computeInterfaceTypeSet`.
struct Gathered {
    /// The interface whose type set is computed.
    interface: IfaceRef,
    /// The methods so far.
    methods: Vec<Method>,
    /// Their ids.
    met: Ids,
    /// The element that brought each method, kept while a checker
    /// reads.
    from: Vec<Option<u32>>,
}

impl Gathered {
    /// Adds `method`, which the element `from` brought or the interface
    /// declares itself, unless the set has one of its id. A checker
    /// that reads is told of that one.
    fn add(&mut self, store: &Store, method: Method, from: Option<u32>) {
        let place = self.met.place(store, store.objects.get(method.obj));
        let watch = store.types.watch();
        if place == self.methods.len() {
            self.methods.push(method);
            if watch.is_on() {
                self.from.push(from);
            }
        } else if let Some(other) = self.methods.get(place) {
            watch.find(Found::Twice {
                interface: self.interface,
                method: method.obj,
                from,
                other: other.obj,
                other_from: self.from.get(place).copied().flatten(),
            });
        }
    }
}

/// Whether `typ` is a defined type of another package than the one
/// that a checker reads: the first half of Go's `isImportedConstraint`.
fn imported(cx: &Compare<'_>, typ: In) -> bool {
    let store = cx.store();
    let Type::Named(at) = store.types.get(cx.open(typ).typ) else {
        return false;
    };
    let obj = store
        .types
        .named(at)
        .and_then(|named| store.objects.get(named.obj));
    let pkg = obj.and_then(|obj| obj.pkg);
    pkg.is_some_and(|pkg| !store.types.watch().reads(pkg))
}

/// What the embedded type `typ` adds, the element `index` of the
/// interface, whose methods go to `all`. None for one that Go leaves
/// out.
fn element(cx: &mut Compare<'_>, typ: In, index: u32, all: &mut Gathered) -> Option<Element> {
    let watch = cx.store().types.watch();
    // Only at a place in the source that a checker reads does Go ask
    // whether the Go version has the element.
    let placed = cx.store().types.interface(all.interface).places == Places::Present;
    let early = watch.is_early() && watch.notes() && placed;
    if let Some((interface, env)) = cx.interface(typ) {
        if cx.is_type_param(typ) {
            cx.fail();
            return None;
        }
        let set = cx.interface_set(interface, env);
        if early && !set.is_method_set() && imported(cx, typ) {
            watch.find(Found::Constraint {
                interface: all.interface,
                element: index,
            });
            return None;
        }
        for &method in &set.methods {
            all.add(cx.store(), method, Some(index));
        }
        return Some(Element {
            terms: set.terms.clone(),
            comparable: set.comparable,
        });
    }
    let under = cx.under(typ);
    let node = under.map(|under| cx.store().types.get(under.typ));
    let union = under.filter(|_| matches!(node, Some(Type::Union(_))));
    if union.is_none() && under.is_some_and(|under| !cx.is_valid(under)) {
        return None;
    }
    let interface = all.interface;
    if early {
        watch.find(Found::Early {
            interface,
            element: index,
        });
        return None;
    }
    let terms = if let Some(union) = union {
        let terms = union_set(cx, union);
        if terms.is_none() {
            watch.find(Found::Long {
                interface,
                element: index,
            });
        }
        terms?
    } else {
        Terms::Of(vec![Typed {
            tilde: false,
            at: typ,
        }])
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
    let mut all = Gathered {
        interface: at,
        methods: Vec::with_capacity(own.len()),
        met: Ids::with_room(own.len()),
        from: Vec::new(),
    };
    for &obj in own {
        all.add(store, Method { obj, env }, None);
    }
    let mut terms = Terms::All;
    let mut comparable = false;
    for (index, &typ) in (0..).zip(interface.embeddeds.of(&pools.types)) {
        if let Some(element) = element(cx, In { typ, env }, index, &mut all) {
            (terms, comparable) = narrow(cx, &terms, comparable, &element);
        }
    }
    let mut methods = all.methods;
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
    // Nearly every set that is asked for is kept already.
    if let Some(set) = store.types.type_set(at).and_then(OnceLock::get) {
        return Some(set);
    }
    match Compare::new(store).interface_set(at, Env::NONE) {
        Cow::Borrowed(set) => Some(set),
        Cow::Owned(_) => None,
    }
}

/// Whether the constraint of the type parameter `typ` has a type set
/// that is computed and empty, as Go's `hasEmptyTypeset`, which a
/// message asks. Nothing is computed for it.
#[must_use]
pub fn has_empty_type_set(store: &Store, typ: TypeId) -> bool {
    let types = &store.types;
    let Type::TypeParam(param) = types.get(unalias(store, typ)) else {
        return false;
    };
    let under = param.bound.and_then(|bound| {
        let bound = unalias(store, bound);
        let Type::Named(at) = types.get(bound) else {
            return Some(bound);
        };
        let named = types.named_at(at)?;
        named.underlying.or_else(|| types.late_under(at))
    });
    let Some(Type::Interface(at)) = under.map(|under| types.get(under)) else {
        return false;
    };
    let set = types.type_set(at).and_then(OnceLock::get);
    set.is_some_and(TypeSet::is_empty)
}

/// Computes the type set of the interface type `interface` unless it
/// is kept already: what Go's checker does for each interface type of
/// the source once the declarations are checked.
pub fn settle_type_set(store: &Store, interface: TypeId) {
    if let Type::Interface(at) = store.types.get(interface)
        && store.types.type_set(at).and_then(OnceLock::get).is_none()
    {
        Compare::new(store).interface_set(at, Env::NONE);
    }
}
