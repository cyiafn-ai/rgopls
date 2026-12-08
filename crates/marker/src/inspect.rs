//! The markers that check what the server says about the code: `diag`,
//! `hover`, `hovererr` and `signature`.

use goregexp::Regex;
use gosyntax::literal::quote;
use json::Value;
use protocol::Location;

use crate::args::{self, Args};
use crate::locate;
use crate::named;
use crate::navigate::{in_buffer, place};
use crate::outcome::Halt;
use crate::run::{Diagnostic, Mark, Run};
use crate::wire::{self, member, text};

/// Takes the first diagnostic that starts where `location` does and whose
/// message `regex` matches, so that no other marker gets it: upstream's
/// `removeDiagnostic`. With `exact` it has to end where the place ends.
/// Without such a diagnostic this is the error to report.
pub fn claim(
    run: &mut Run<'_>,
    location: &Location,
    regex: &Regex,
    exact: bool,
) -> Result<Diagnostic, Halt> {
    let claimed = run.diagnostics.iter().position(|diagnostic| {
        diagnostic.uri == location.uri
            && diagnostic.range.start == location.range.start
            && regex.is_match(diagnostic.message.as_bytes())
            && (!exact || diagnostic.range.end == location.range.end)
    });
    let Some(claimed) = claimed else {
        let place = locate::show(run, location);
        let pattern = quote(regex.as_str());
        return Err(Halt::Error(format!(
            "no diagnostic at {place} matches {pattern}"
        )));
    };
    Ok(run.diagnostics.remove(claimed))
}

/// `@diag(location, regexp, exact=bool)` claims a diagnostic that starts
/// at a place and whose message the expression matches. With `exact` it
/// has to end where the place ends, too.
pub fn diag<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let location = args.location(run, mark)?;
    let regex = args.regex(run)?;
    args.end()?;
    let exact = named::switch(run, mark, "exact");
    claim(run, &location, regex, exact).map(|_| ())
}

/// What `textDocument/hover` gives for `source`: the text and the place
/// it is about, or nothing. An error is the text upstream's editor gives.
fn hover_at(run: &mut Run<'_>, source: &Location) -> Result<Result<Value<'static>, String>, Halt> {
    if let Err(error) = in_buffer(run, source) {
        return Ok(Err(error));
    }
    let answer = run.call("textDocument/hover", &place(source, source.range))?;
    Ok(answer.map_err(|error| format!("hover: {error}")))
}

/// `@hover(source, destination, matcher)` checks the text of a hover and
/// the place it is about.
pub fn hover<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let destination = args.location(run, mark)?;
    let matcher = args.matcher(run)?;
    args.end()?;
    let result = hover_at(run, &source)?.map_err(Halt::Fatal)?;
    let (about, text) = if result.is_null() {
        (Location::default(), String::new())
    } else {
        let range = result.get("range").and_then(wire::range_of);
        let about = Location {
            uri: source.uri,
            range: range.unwrap_or_default(),
        };
        let value = result
            .get("contents")
            .and_then(|contents| contents.get("value"));
        let text = value.and_then(Value::as_str).unwrap_or_default();
        (about, text.replace(&run.workdir, "$WORKDIR"))
    };
    if about != destination {
        let (got, want) = (locate::show(run, &about), locate::show(run, &destination));
        let message = format!("hover location does not match:\n\tgot: {got}\n\twant {want})");
        run.error(mark, &message);
    }
    args::check(run, mark, matcher, &text);
    Ok(())
}

/// `@hovererr(source, matcher)` checks that a hover fails, and how.
pub fn hovererr<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let matcher = args.matcher(run)?;
    args.end()?;
    let answer = hover_at(run, &source)?;
    args::check_error(run, mark, matcher, answer);
    Ok(())
}

/// `@signature(location, label, active)` checks the one signature the
/// server shows at a place, and which of its parameters is the active
/// one, -1 for none. An empty label wants no signature.
pub fn signature<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let label = args.text(run)?;
    let active = args.int(run)?;
    args.end()?;
    let answer = run.call("textDocument/signatureHelp", &place(&source, source.range))?;
    let help = answer.map_err(Halt::Fatal)?;
    let signatures = help.get("signatures").and_then(Value::as_array);
    let signatures = signatures.unwrap_or_default().iter();
    let labels: Vec<&str> = signatures.map(|shown| text(shown, "label")).collect();
    let shown = labels.join(" ");
    if label.is_empty() {
        if !labels.is_empty() {
            run.error(
                mark,
                &format!("signatureHelp = [{shown}], want 0 signatures"),
            );
        }
        return Ok(());
    }
    let [got] = labels.as_slice() else {
        return Err(Halt::Error(format!(
            "signatureHelp = [{shown}], want exactly 1 signature"
        )));
    };
    if *got != label {
        let (got, want) = (quote(got), quote(label));
        run.error(
            mark,
            &format!("signatureHelp: got label {got}, want {want}"),
        );
    }
    let got = member(&help, "activeParameter").and_then(Value::as_i64);
    let got = got.unwrap_or(-1);
    if got != active {
        run.error(
            mark,
            &format!("signatureHelp: got active parameter {got}, want {active}"),
        );
    }
    Ok(())
}
