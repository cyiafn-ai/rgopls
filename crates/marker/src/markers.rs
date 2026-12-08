//! The table of markers: upstream's `valueMarkerFuncs` and
//! `actionMarkerFuncs`.

use crate::args::Args;
use crate::inspect;
use crate::navigate;
use crate::outcome::Halt;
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
const LATER: [&str; 33] = [
    "item",
    "hiloc",
    "target",
    "acceptcompletion",
    "codeaction",
    "codelenses",
    "complete",
    "documentlink",
    "foldingrange",
    "format",
    "highlight",
    "highlightall",
    "incomingcalls",
    "inlayhints",
    "outgoingcalls",
    "preparerename",
    "rank",
    "rename",
    "renameerr",
    "resolvetarget",
    "selectionrange",
    "signature",
    "snippet",
    "subtypes",
    "supertypes",
    "quickfix",
    "quickfixerr",
    "symbol",
    "token",
    "workspacesymbol",
    "mcptool",
    "codelens",
    "inlayhint",
];

/// The marker named `name`.
pub fn find(name: &str) -> Marker {
    match name {
        "loc" => Marker::Value(navigate::loc),
        "defloc" => Marker::Value(navigate::defloc),
        "def" => Marker::Action(navigate::def, &[]),
        "diag" => Marker::Action(inspect::diag, &["exact"]),
        "hover" => Marker::Action(inspect::hover, &[]),
        "hovererr" => Marker::Action(inspect::hovererr, &[]),
        "implementation" => Marker::Action(navigate::implementation, &["err"]),
        "refs" => Marker::Action(navigate::refs, &[]),
        "typedef" => Marker::Action(navigate::typedef, &["err"]),
        _ if LATER.contains(&name) => Marker::Later,
        _ => Marker::Extra,
    }
}
