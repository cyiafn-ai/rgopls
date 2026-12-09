//! What is observed for `infer`: the type arguments that are inferred
//! for a call, or what Go says where there are none.

use std::fmt::Write as _;

use super::machine::{Machine, Word};
use super::unifying::maybe_types;
use crate::{
    Argument, ArgumentKind, Call, Qualifier, TypeId, Uninferred, Wording, infer, type_string,
};

/// What the word `fer:2:1:1:0:74` asks, taken from the stack.
struct Asked {
    tparams: Vec<TypeId>,
    targs: Vec<Option<TypeId>>,
    params: Vec<TypeId>,
    args: Vec<Argument>,
    interfaces: bool,
    reverse: bool,
}

impl Asked {
    fn take(machine: &mut Machine, word: &str) -> Option<Self> {
        let word = Word(word.split(':').collect());
        let kinds = word.0.get(5)?.bytes().map(|mode| match mode {
            b'0' => ArgumentKind::Invalid,
            b'7' => ArgumentKind::Value,
            _ => ArgumentKind::Other,
        });
        let kinds: Vec<ArgumentKind> = kinds.collect();
        // The recorder has no program with no type for a parameter or
        // an argument.
        let types = maybe_types(machine, 2 * kinds.len())?;
        let types = types.into_iter().collect::<Option<Vec<TypeId>>>()?;
        let pairs = types.chunks(2).zip(kinds);
        let (params, args) = pairs
            .map(|(pair, kind)| {
                let (&param, &typ) = (pair.first()?, pair.last()?);
                Some((param, Argument { typ, kind }))
            })
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .unzip();
        let targs = maybe_types(machine, word.count(2)?)?;
        let tparams = machine.tparams(word.count(1)?)?;
        Some(Self {
            tparams,
            targs,
            params,
            args,
            interfaces: word.flag(3),
            reverse: word.flag(4),
        })
    }

    /// The texts of the types of the arguments.
    fn arguments(&self, machine: &Machine, qualifier: Qualifier) -> Vec<String> {
        let text = |arg: &Argument| type_string(&machine.store, Some(arg.typ), qualifier);
        self.args.iter().map(text).collect()
    }

    /// What Go says of `why`, as the recorder writes it.
    fn said(&self, machine: &Machine, why: &Uninferred, qualifier: Qualifier) -> Option<String> {
        let detail = match *why {
            Uninferred::Invalid => return Some("none".to_owned()),
            Uninferred::Mismatch { arg, .. } => format!("a{arg}"),
            // The recorder declares a type parameter nowhere.
            Uninferred::Unsatisfied { .. }
            | Uninferred::Untyped { .. }
            | Uninferred::Unknown { .. } => "-".to_owned(),
        };
        let wording = Wording {
            qualifier,
            tparams: &self.tparams,
            detail: &detail,
            reverse: self.reverse,
        };
        Some(format!("err {}", why.text(&machine.store, &wording)?))
    }
}

/// The answer of an `infer` record for the last word of its program.
/// None where Go panics.
pub fn of_infer(machine: &mut Machine, word: &str) -> Option<String> {
    let asked = Asked::take(machine, word)?;
    let qualifier = Qualifier::Name(*machine.pkgs.first()?);
    let were = asked.arguments(machine, qualifier);
    let call = Call {
        tparams: &asked.tparams,
        targs: &asked.targs,
        params: &asked.params,
        args: &asked.args,
        interfaces: asked.interfaces,
    };
    let mut out = match infer(&mut machine.store, None, &call)? {
        Ok(targs) => {
            let mut out = "ok".to_owned();
            for targ in targs {
                write!(
                    out,
                    " {}",
                    type_string(&machine.store, Some(targ), qualifier)
                )
                .ok()?;
            }
            out
        }
        Err(why) => asked.said(machine, &why, qualifier)?,
    };
    // A generic function that was an argument can have lost its type
    // parameters.
    let now = asked.arguments(machine, qualifier);
    for (index, (now, was)) in now.iter().zip(&were).enumerate() {
        if now != was {
            write!(out, " !{index}={now}").ok()?;
        }
    }
    Some(out)
}
