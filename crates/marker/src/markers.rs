//! The table of markers: upstream's `valueMarkerFuncs` and
//! `actionMarkerFuncs`.

use crate::args::Args;
use crate::codeaction;
use crate::inspect;
use crate::navigate;
use crate::outcome::Halt;
use crate::rewrite;
use crate::run::{Bound, Mark, Run};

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

/// The markers of upstream that this runner does not have yet.
const LATER: [&str; 27] = [
    "item",
    "hiloc",
    "target",
    "acceptcompletion",
    "codelenses",
    "complete",
    "documentlink",
    "foldingrange",
    "highlight",
    "highlightall",
    "incomingcalls",
    "inlayhints",
    "outgoingcalls",
    "preparerename",
    "rank",
    "resolvetarget",
    "selectionrange",
    "signature",
    "snippet",
    "subtypes",
    "supertypes",
    "symbol",
    "token",
    "workspacesymbol",
    "mcptool",
    "codelens",
    "inlayhint",
];

/// The named arguments `@codeaction` takes.
const CODEACTION: [&str; 8] = [
    "end", "diag", "action", "result", "edit", "err", "answers", "title",
];

/// The marker named `name`.
pub fn find(name: &str) -> Marker {
    match name {
        "loc" => Marker::Value(navigate::loc),
        "defloc" => Marker::Value(navigate::defloc),
        "codeaction" => Marker::Action(codeaction::codeaction, &CODEACTION),
        "def" => Marker::Action(navigate::def, &[]),
        "diag" => Marker::Action(inspect::diag, &["exact"]),
        "format" => Marker::Action(rewrite::format, &[]),
        "hover" => Marker::Action(inspect::hover, &[]),
        "hovererr" => Marker::Action(inspect::hovererr, &[]),
        "implementation" => Marker::Action(navigate::implementation, &["err"]),
        "quickfix" => Marker::Action(codeaction::quickfix, &[]),
        "quickfixerr" => Marker::Action(codeaction::quickfixerr, &[]),
        "refs" => Marker::Action(navigate::refs, &[]),
        "rename" => Marker::Action(rewrite::rename, &[]),
        "renameerr" => Marker::Action(rewrite::renameerr, &[]),
        "typedef" => Marker::Action(navigate::typedef, &["err"]),
        _ if LATER.contains(&name) => Marker::Later,
        _ => Marker::Extra,
    }
}
