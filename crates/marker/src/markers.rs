//! The table of markers: upstream's `valueMarkerFuncs` and
//! `actionMarkerFuncs`.

use crate::args::Args;
use crate::codeaction;
use crate::completion;
use crate::hierarchy;
use crate::highlight;
use crate::inspect;
use crate::lenses;
use crate::navigate;
use crate::outcome::Halt;
use crate::ranges;
use crate::rewrite;
use crate::run::{Bound, Mark, Run};
use crate::symbols;
use crate::targets;
use crate::tokens;

/// A marker that binds its first argument to what this returns.
pub type Binding = for<'t> fn(&mut Run<'t>, &Mark<'t>, &mut Args<'t>) -> Result<Bound, Halt>;

/// A marker that checks something.
pub type Action = for<'t> fn(&mut Run<'t>, &Mark<'t>, &mut Args<'t>) -> Result<(), Halt>;

/// What the name of a note stands for.
#[derive(Clone, Copy, Debug)]
pub enum Marker {
    /// A value marker. It runs when the test starts.
    Value(Binding),
    /// An action marker, and the named arguments it takes. It runs after
    /// every value marker.
    Action(Action, &'static [&'static str]),
    /// A marker of upstream that this runner does not have yet.
    Later,
    /// No marker: a note that another marker may use.
    Extra,
}

/// The named arguments `@codeaction` takes.
const CODEACTION: [&str; 8] = [
    "end", "diag", "action", "result", "edit", "err", "answers", "title",
];

/// The marker named `name`.
pub fn find(name: &str) -> Marker {
    match name {
        "loc" => Marker::Value(navigate::loc),
        "defloc" => Marker::Value(navigate::defloc),
        "item" => Marker::Value(completion::item),
        "hiloc" => Marker::Value(highlight::hiloc),
        "target" => Marker::Value(targets::target),
        "acceptcompletion" => Marker::Action(completion::acceptcompletion, &[]),
        "codeaction" => Marker::Action(codeaction::codeaction, &CODEACTION),
        "codelenses" => Marker::Action(lenses::codelenses, &[]),
        "complete" => Marker::Action(completion::complete, &[]),
        "def" => Marker::Action(navigate::def, &[]),
        "diag" => Marker::Action(inspect::diag, &["exact"]),
        "documentlink" => Marker::Action(ranges::documentlink, &[]),
        "foldingrange" => Marker::Action(ranges::foldingrange, &[]),
        "format" => Marker::Action(rewrite::format, &[]),
        "highlight" => Marker::Action(highlight::highlight, &[]),
        "highlightall" => Marker::Action(highlight::highlightall, &[]),
        "hover" => Marker::Action(inspect::hover, &[]),
        "hovererr" => Marker::Action(inspect::hovererr, &[]),
        "implementation" => Marker::Action(navigate::implementation, &["err"]),
        "incomingcalls" => Marker::Action(hierarchy::incomingcalls, &[]),
        "inlayhints" => Marker::Action(ranges::inlayhints, &[]),
        "outgoingcalls" => Marker::Action(hierarchy::outgoingcalls, &[]),
        "preparerename" => Marker::Action(rewrite::preparerename, &["span"]),
        "quickfix" => Marker::Action(codeaction::quickfix, &[]),
        "quickfixerr" => Marker::Action(codeaction::quickfixerr, &[]),
        "rank" => Marker::Action(completion::rank, &[]),
        "refs" => Marker::Action(navigate::refs, &[]),
        "rename" => Marker::Action(rewrite::rename, &[]),
        "renameerr" => Marker::Action(rewrite::renameerr, &[]),
        "resolvetarget" => Marker::Action(targets::resolvetarget, &["err"]),
        "selectionrange" => Marker::Action(ranges::selectionrange, &[]),
        "signature" => Marker::Action(inspect::signature, &[]),
        "snippet" => Marker::Action(completion::snippet, &[]),
        "subtypes" => Marker::Action(hierarchy::subtypes, &[]),
        "supertypes" => Marker::Action(hierarchy::supertypes, &[]),
        "symbol" => Marker::Action(symbols::symbol, &[]),
        "token" => Marker::Action(tokens::token, &[]),
        "typedef" => Marker::Action(navigate::typedef, &["err"]),
        "workspacesymbol" => Marker::Action(symbols::workspacesymbol, &[]),
        "mcptool" => Marker::Later,
        _ => Marker::Extra,
    }
}
