//! The markers about the highlights of a document: `hiloc`, `highlight`
//! and `highlightall`.

use gosyntax::literal::quote;
use json::Value;
use protocol::{Location, Range};

use crate::args::Args;
use crate::locate;
use crate::navigate::{in_buffer, place};
use crate::outcome::Halt;
use crate::run::{Bound, Highlight, Mark, Run};
use crate::wire;

/// `@hiloc(name, location, kind)` binds a name to a highlight: a place
/// and one of the kinds `text`, `read` and `write`.
pub fn hiloc<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<Bound, Halt> {
    let location = args.location(run, mark)?;
    let name = args.name(run)?;
    args.end()?;
    let kinds = ["text", "read", "write"];
    let kind = kinds.iter().zip(1..).find(|(kind, _)| **kind == name);
    if kind.is_none() {
        let name = quote(name);
        run.error(mark, &format!("invalid highlight kind: {name}"));
    }
    Ok(Bound::Highlight(Highlight {
        range: location.range,
        kind: kind.map_or(0, |(_, number)| number),
    }))
}

/// The highlights a result holds, in the order of their ranges. A
/// highlight without a kind has kind 0, as in Go.
fn highlights(result: &Value<'_>) -> Vec<Highlight> {
    let highlight = |item: &Value<'_>| {
        let kind = item.get("kind").and_then(Value::as_i64).unwrap_or_default();
        let range = item.get("range").and_then(wire::range_of);
        Highlight {
            range: range.unwrap_or_default(),
            kind: u32::try_from(kind).unwrap_or_default(),
        }
    };
    let items = result.as_array().unwrap_or_default();
    let mut found: Vec<Highlight> = items.iter().map(highlight).collect();
    found.sort();
    found
}

/// The place of `highlight` in the file of `mark`.
fn place_of(run: &Run<'_>, mark: &Mark<'_>, highlight: Highlight) -> Location {
    Location {
        uri: run.editor.uri(&mark.file.name),
        range: highlight.range,
    }
}

/// The highlights the server gives for the start of `location`:
/// upstream's `Env.DocumentHighlight`, which ends the test when it
/// fails.
fn ask(run: &mut Run<'_>, location: &Location) -> Result<Vec<Highlight>, Halt> {
    in_buffer(run, location).map_err(Halt::Fatal)?;
    // Upstream says that nothing is selected.
    let params = place(location, Range::default());
    let answer = run.call("textDocument/documentHighlight", &params)?;
    Ok(highlights(&answer.map_err(Halt::Fatal)?))
}

/// The report that the highlights asked for at `source` are `got`.
fn mismatch(source: &str, want: &[Highlight], got: &[Highlight]) -> String {
    let shown = |highlights: &[Highlight]| {
        let shown: Vec<String> = highlights.iter().map(Highlight::go_value).collect();
        shown.join(" ")
    };
    let (want, got) = (shown(want), shown(got));
    format!("DocumentHighlight({source}) mismatch (-want +got):\nwant: {want}\ngot:  {got}")
}

/// `@highlight(source, want...)` checks the highlights the server gives
/// for the start of a highlight, in the file of the note.
pub fn highlight<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let source = args.highlight(run)?;
    let mut want = args.highlights(run)?;
    want.sort();
    let got = ask(run, &place_of(run, mark, source))?;
    if got != want {
        run.error(mark, &mismatch(&source.go_value(), &want, &got));
    }
    Ok(())
}

/// `@highlightall(all...)` checks that the server gives every one of
/// some highlights when it is asked for the start of each.
pub fn highlightall<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let mut all = args.highlights(run)?;
    all.sort();
    for source in &all {
        let location = place_of(run, mark, *source);
        let got = ask(run, &location)?;
        if got != all {
            // Upstream shows a place in a report as where it is.
            let source = locate::show(run, &location);
            run.error(mark, &mismatch(&source, &all, &got));
        }
    }
    Ok(())
}
