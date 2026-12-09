//! What is observed for `unify`: what a unifier answers for pairs of
//! types and what its type parameters stand for afterwards.

use std::fmt::Write as _;

use super::machine::{Machine, Word};
use crate::{Mode, Qualifier, TypeId, Unifier, fulfil, name, type_string};

/// Takes `count` types that may be none, in the order they were
/// pushed.
fn maybe_types(machine: &mut Machine, count: usize) -> Option<Vec<Option<TypeId>>> {
    let mut list = (0..count)
        .map(|_| machine.typ().map(|typ| typ.0))
        .collect::<Option<Vec<_>>>()?;
    list.reverse();
    Some(list)
}

/// What a unifier is asked: the type parameters it binds, the types
/// that some of them have, whether interfaces are inferred from, and
/// the pairs with their modes.
pub struct Asked {
    pub tparams: Vec<TypeId>,
    pub targs: Vec<Option<TypeId>>,
    pub interfaces: bool,
    pub pairs: Vec<Pair>,
}

/// Two types to unify and how.
pub struct Pair {
    pub x: Option<TypeId>,
    pub y: Option<TypeId>,
    pub mode: Mode,
}

impl Asked {
    /// Takes what the word `nify:2:1:1:02` asks from the stack.
    fn take(machine: &mut Machine, word: &str) -> Option<Self> {
        let word = Word(word.split(':').collect());
        let modes = word.0.get(4)?.bytes().map(|mode| match mode {
            b'0' => Some(Mode::Inexact),
            b'1' => Some(Mode::Assign),
            b'2' => Some(Mode::Exact),
            b'3' => Some(Mode::AssignExact),
            _ => None,
        });
        let modes = modes.collect::<Option<Vec<_>>>()?;
        let types = maybe_types(machine, 2 * modes.len())?;
        let pairs = types.chunks(2).zip(modes);
        let pairs = pairs.map(|(pair, mode)| {
            let (&x, &y) = (pair.first()?, pair.last()?);
            Some(Pair { x, y, mode })
        });
        let pairs = pairs.collect::<Option<Vec<_>>>()?;
        let targs = maybe_types(machine, word.count(2)?)?;
        let tparams = machine.tparams(word.count(1)?)?;
        Some(Self {
            tparams,
            targs,
            interfaces: word.flag(3),
            pairs,
        })
    }

    /// The answers of a new unifier, and what it knows afterwards.
    /// None where Go panics.
    pub fn answer(&self, machine: &Machine) -> Option<String> {
        let store = &machine.store;
        let mut unifier = Unifier::new(store, &self.tparams, &self.targs, self.interfaces);
        let mut out = String::new();
        for pair in &self.pairs {
            let yes = unifier.unify(pair.x, pair.y, pair.mode);
            out.push(if yes { 't' } else { 'f' });
        }
        for &tparam in &self.tparams {
            let crate::Type::TypeParam(param) = machine.node(tparam) else {
                return None;
            };
            let stands = unifier.at(tparam);
            let text = stands.map_or_else(
                || "-".to_owned(),
                |typ| type_string(store, Some(typ), Qualifier::Path),
            );
            let first = self
                .tparams
                .iter()
                .position(|&other| unifier.joined(other, tparam))?;
            write!(out, " {}={text}@{first}", name(store, param.obj)).ok()?;
        }
        write!(out, " ?{}", unifier.unknowns()).ok()?;
        (!unifier.broken()).then_some(out)
    }
}

/// The answer of a `unify` record for the last word of its program.
/// The unifier is made and asked again after what it needed of an
/// instance is made.
pub fn of_unify(machine: &mut Machine, word: &str) -> Option<String> {
    let asked = Asked::take(machine, word)?;
    loop {
        let answer = asked.answer(machine);
        if !fulfil(&mut machine.store) {
            return answer;
        }
    }
}

/// The type that `program` leaves on top.
fn made(machine: &mut Machine, program: &str) -> TypeId {
    let Some(super::machine::Item::Type(Some(typ))) = machine.run(program) else {
        panic!("{program} makes no type");
    };
    typ
}

#[test]
fn a_type_parameter_that_is_not_bound_stands_for_nothing() {
    let mut machine = Machine::new();
    let bound = made(&mut machine, "univ:any tparam:1:P");
    let free = made(&mut machine, "univ:any tparam:1:Q");
    let int = made(&mut machine, "basic:2");
    let mut unifier = Unifier::new(&machine.store, &[bound], &[], true);
    assert!(!unifier.joined(free, free));
    assert!(unifier.joined(bound, bound));
    // A type parameter that is not bound is a type like any other.
    assert!(unifier.unify(Some(bound), Some(free), Mode::Assign));
    assert_eq!(unifier.at(bound), Some(free));
    assert_eq!(unifier.at(free), None);
    assert!(!unifier.joined(bound, free));
    assert!(!unifier.unify(Some(free), Some(int), Mode::Assign));
    assert_eq!(unifier.unknowns(), 0);
    assert!(!unifier.broken());
}

#[test]
fn more_types_than_type_parameters_break_a_unifier() {
    let mut machine = Machine::new();
    let bound = made(&mut machine, "univ:any tparam:1:P");
    let int = made(&mut machine, "basic:2");
    let given = [Some(int), Some(int)];
    assert!(Unifier::new(&machine.store, &[bound], &given, true).broken());
    assert!(!Unifier::new(&machine.store, &[bound], &given[..1], true).broken());
}
