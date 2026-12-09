//! What the type parameters of a unification stand for so far: the
//! handles of Go's `unifier`.

use crate::id::TypeId;

/// A type parameter that a unifier finds a type for.
#[derive(Clone, Copy, Debug)]
struct Bound {
    param: TypeId,
    /// The place in the list whose `stands` is the type of this one:
    /// two type parameters that were unified have one.
    handle: usize,
    stands: Option<TypeId>,
}

/// The type parameters that a unifier finds types for, each with the
/// type it has. Those that were unified with each other share one
/// type, also before there is one.
#[derive(Debug)]
pub struct Bindings {
    bound: Vec<Bound>,
}

impl Bindings {
    /// The type parameters `tparams`, of which the first have the
    /// types `targs` where those are not none.
    pub fn new(tparams: &[TypeId], targs: &[Option<TypeId>]) -> Self {
        let mut bound: Vec<Bound> = Vec::with_capacity(tparams.len());
        for (at, &param) in tparams.iter().enumerate() {
            let stands = targs.get(at).copied().flatten();
            // A type parameter that is listed twice is the later one.
            if let Some(earlier) = bound.iter_mut().find(|earlier| earlier.param == param) {
                earlier.stands = stands;
            } else {
                let handle = bound.len();
                bound.push(Bound {
                    param,
                    handle,
                    stands,
                });
            }
        }
        Self { bound }
    }

    /// The place of the type parameter `tparam`, if it is one of them.
    pub fn place(&self, tparam: TypeId) -> Option<usize> {
        self.bound.iter().position(|bound| bound.param == tparam)
    }

    /// The place that holds the type of the type parameter at `place`.
    fn handle(&self, place: usize) -> usize {
        self.bound.get(place).map_or(place, |bound| bound.handle)
    }

    /// What the type parameter at `place` stands for.
    pub fn stands(&self, place: usize) -> Option<TypeId> {
        self.bound.get(self.handle(place))?.stands
    }

    /// Gives the type parameter at `place`, and those unified with it,
    /// the type `typ`. `false` where there is no type to give.
    pub fn set(&mut self, place: usize, typ: Option<TypeId>) -> bool {
        let handle = self.handle(place);
        match self.bound.get_mut(handle) {
            Some(held) if typ.is_some() => held.stands = typ,
            _ => return false,
        }
        true
    }

    /// Go's `unifier.join`: the type parameters at two places share
    /// one type from now on. `false` when each has a type of its own
    /// already.
    pub fn join(&mut self, x: usize, y: usize) -> bool {
        let (first, second) = (self.handle(x), self.handle(y));
        let (from, to) = match (self.stands(x), self.stands(y)) {
            (Some(_), Some(_)) => return first == second,
            (Some(_), None) => (second, first),
            (None, _) => (first, second),
        };
        for bound in &mut self.bound {
            if bound.handle == from {
                bound.handle = to;
            }
        }
        true
    }

    /// Whether two type parameters were unified with each other.
    pub fn joined(&self, x: TypeId, y: TypeId) -> bool {
        let handle = |tparam| self.place(tparam).map(|place| self.handle(place));
        handle(x).is_some() && handle(x) == handle(y)
    }

    /// How many type parameters have no type.
    pub fn unknowns(&self) -> usize {
        let unknown = |place: &usize| self.stands(*place).is_none();
        (0..self.bound.len()).filter(unknown).count()
    }
}
