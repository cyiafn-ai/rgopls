//! The markers that walk the calls of a function and the types around a
//! type: `incomingcalls`, `outgoingcalls`, `subtypes` and `supertypes`.

use json::Value;
use protocol::Location;

use crate::args::Args;
use crate::locate;
use crate::navigate::{differ, place};
use crate::outcome::Halt;
use crate::run::{Mark, Run};
use crate::wire::{self, text};

/// One of the two hierarchies of the protocol.
struct Hierarchy {
    /// The request that gives the item of a place.
    prepare: &'static str,
    /// What upstream calls that request.
    prepared: &'static str,
    /// What upstream calls the item and the hierarchy: `call` or `type`.
    noun: &'static str,
}

const CALLS: Hierarchy = Hierarchy {
    prepare: "textDocument/prepareCallHierarchy",
    prepared: "PrepareCallHierarchy",
    noun: "call",
};

const TYPES: Hierarchy = Hierarchy {
    prepare: "textDocument/prepareTypeHierarchy",
    prepared: "PrepareTypeHierarchy",
    noun: "type",
};

/// The place a hierarchy item is at. What the item leaves out is zero,
/// as in Go.
fn at(item: &Value<'_>) -> Location {
    let range = item.get("range").and_then(wire::range_of);
    Location {
        uri: text(item, "uri").to_owned(),
        range: range.unwrap_or_default(),
    }
}

/// Asks the server for the one item of `source`, which has to be at
/// `source`, and then with `method` for what is around the item. The
/// item goes back as the server gave it.
fn around(
    run: &mut Run<'_>,
    source: &Location,
    hierarchy: &Hierarchy,
    method: &str,
) -> Result<Vec<Value<'static>>, Halt> {
    let Hierarchy {
        prepare,
        prepared,
        noun,
    } = hierarchy;
    let answer = run.call(prepare, &place(source, source.range))?;
    let answer = answer.map_err(|error| Halt::Error(format!("{prepared} failed: {error}")))?;
    let [item] = answer.as_array().unwrap_or_default() else {
        let count = answer.as_array().unwrap_or_default().len();
        return Err(Halt::Error(format!(
            "{prepared} returned {count} items, want exactly 1"
        )));
    };
    let found = at(item);
    if found != *source {
        let (found, source) = (locate::go_value(&found), locate::go_value(source));
        return Err(Halt::Error(format!(
            "{prepared} found {noun} {found}, want {source}"
        )));
    }
    let params = Value::from([("item", item.clone())]);
    let answer = run.call(method, &params)?;
    let answer =
        answer.map_err(|error| Halt::Error(format!("{noun} hierarchy failed: {error}")))?;
    Ok(answer.as_array().unwrap_or_default().to_vec())
}

/// `@name(source, want...)` for the calls on one side of a function:
/// checks the places of the functions at the `end` of each call, in any
/// order.
fn calls<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
    [method, end]: [&str; 2],
) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let want = args.locations(run, mark)?;
    let calls = around(run, &source, &CALLS, method)?;
    let zero = Value::Null;
    let got: Vec<Location> = calls
        .iter()
        .map(|call| at(call.get(end).unwrap_or(&zero)))
        .collect();
    let name = &mark.note.name;
    differ(run, &got, &want).map_or(Ok(()), |difference| {
        Err(Halt::Error(format!("{name} failed: {difference}")))
    })
}

/// `@incomingcalls(source, want...)` checks which functions call the
/// function at a place.
pub fn incomingcalls<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    calls(run, mark, args, ["callHierarchy/incomingCalls", "from"])
}

/// `@outgoingcalls(source, want...)` checks which functions the function
/// at a place calls.
pub fn outgoingcalls<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    calls(run, mark, args, ["callHierarchy/outgoingCalls", "to"])
}

/// `@name(source, want...)` for the types on one side of a type: checks
/// their places, in the order the server gives them.
fn types<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
    method: &str,
) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let want = args.locations(run, mark)?;
    let got: Vec<Location> = around(run, &source, &TYPES, method)?
        .iter()
        .map(at)
        .collect();
    if got != want {
        let shown = |places: &[Location]| {
            let shown: Vec<String> = places.iter().map(locate::go_value).collect();
            shown.join(" ")
        };
        let (want, got) = (shown(&want), shown(&got));
        return Err(Halt::Error(format!(
            "type hierarchy: unexpected results (-want +got):\nwant: {want}\ngot:  {got}"
        )));
    }
    Ok(())
}

/// `@subtypes(source, want...)` checks the types that are assignable to
/// the type at a place.
pub fn subtypes<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    types(run, mark, args, "typeHierarchy/subtypes")
}

/// `@supertypes(source, want...)` checks the types that the type at a
/// place is assignable to.
pub fn supertypes<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    types(run, mark, args, "typeHierarchy/supertypes")
}
