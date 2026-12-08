//! The markers about what a name resolves to: `target` and
//! `resolvetarget`.

use gosyntax::literal::quote;
use json::Value;
use protocol::Range;

use crate::args::{self, Args};
use crate::named;
use crate::outcome::Halt;
use crate::ranges::document;
use crate::run::{Bound, Mark, Run, Target};
use crate::wire::{self, text};

/// `@target(name, package, symbol, location)` binds a name to what the
/// server should resolve a symbol to.
pub fn target<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<Bound, Halt> {
    let package = args.text(run)?.to_owned();
    let name = args.text(run)?.to_owned();
    let location = args.location(run, mark)?;
    args.end()?;
    Ok(Bound::Target(Target {
        package,
        name,
        location,
    }))
}

/// The targets that the result of the command holds. Go tells a list
/// that is not there from an empty one.
fn matches(result: &Value<'_>) -> Option<Vec<Target>> {
    let found = result.get("matches")?.as_array()?;
    let target = |found: &Value<'_>| Target {
        package: text(found, "package").to_owned(),
        name: text(found, "name").to_owned(),
        location: found
            .get("location")
            .and_then(wire::location_of)
            .unwrap_or_default(),
    };
    Some(found.iter().map(target).collect())
}

/// `@resolvetarget(target, scope, want..., err=matcher)` checks what the
/// command `gopls.resolve_target` resolves a name to, seen from the file
/// of the note and from the package `scope` when that is given. With
/// `err` it checks the error of the command.
pub fn resolvetarget<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let target = args.text(run)?;
    let scope = args.text(run)?;
    let want = args.targets(run)?;
    let wanted_error = named::matcher(run, mark, "err");
    let mut query = Value::from([
        ("textDocument", document(run, mark)),
        ("target", target.to_owned().into()),
        ("range", wire::range(Range::default())),
    ]);
    if let Some(query) = query.as_object_mut().filter(|_| !scope.is_empty()) {
        query.insert("pkgScope", scope.to_owned().into());
    }
    let params = Value::from([
        ("command", "gopls.resolve_target".into()),
        ("arguments", vec![query].into()),
    ]);
    let answer = run.call("workspace/executeCommand", &params)?;
    if !wanted_error.is_empty() {
        args::check_error(run, mark, wanted_error, answer);
        return Ok(());
    }
    let result = answer.map_err(|error| {
        let target = quote(target);
        Halt::Error(format!("ResolveTarget({target}) failed: {error}"))
    })?;
    wire::fit(&result, "command.ResolveTargetResult")
        .map_err(|error| Halt::Error(format!("failed to unmarshal result: {error}")))?;
    let got = matches(&result);
    // No targets wanted is no list, which an empty list is not.
    let want = (!want.is_empty()).then_some(want);
    if got != want {
        let shown = |targets: &Option<Vec<Target>>| {
            let targets = targets.as_deref().unwrap_or_default();
            let shown: Vec<String> = targets.iter().map(Target::go_value).collect();
            shown.join(" ")
        };
        let (want, got) = (shown(&want), shown(&got));
        run.error(
            mark,
            &format!("unexpected ResolveTarget results (-want +got):\nwant: {want}\ngot:  {got}"),
        );
    }
    Ok(())
}
