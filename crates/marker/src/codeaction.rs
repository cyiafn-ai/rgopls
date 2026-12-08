//! The markers that apply a code action: `codeaction`, `quickfix` and
//! `quickfixerr`.

use goregexp::Regex;
use json::Value;
use protocol::{Location, Range};

use crate::action;
use crate::args::{self, Args, Matcher};
use crate::changes::{self, Changed};
use crate::golden;
use crate::inspect::claim;
use crate::named;
use crate::outcome::{Halt, soft};
use crate::rewrite::{Rewritten, check_changed_files, check_diffs};
use crate::run::{Mark, Run};
use crate::wire;

/// The named arguments of `@codeaction`, one of which says what the
/// marker checks.
const CHECKS: [&str; 5] = ["action", "edit", "result", "err", "title"];

/// What `@codeaction` checks: its named arguments.
struct Wanted<'t> {
    /// The id of the diffs that make the changes of the action.
    edit: &'t str,
    /// The id of the files as the action leaves them.
    result: &'t str,
    /// The id of the action itself, as JSON.
    action: &'t str,
    error: Matcher<'t>,
    title: Matcher<'t>,
}

/// Checks the error of a step against the error the marker wants, or
/// reports it as the failure of `step` when the marker wants none.
fn failed(
    run: &mut Run<'_>,
    mark: &Mark<'_>,
    wanted: Matcher<'_>,
    [step, error]: [&str; 2],
) -> Result<(), Halt> {
    if wanted.is_empty() {
        return Err(Halt::Error(format!("{step} failed: {error}")));
    }
    args::check(run, mark, wanted, error);
    Ok(())
}

/// Compares a code action, written as Go indents JSON, with `@id`.
fn check_action(run: &mut Run<'_>, mark: &Mark<'_>, action: &Value<'_>, id: &str) {
    let written = json::to_string_pretty(action, "\t");
    let root = protocol::uri_from_path(&run.workdir);
    let written = written.replace(&root, "$WORKDIR");
    golden::compare(run, mark, id, "", written.as_bytes());
}

/// The place `@codeaction` asks about: its first argument, up to the end
/// of the place that the named argument `end` gives.
fn span<'t>(run: &mut Run<'t>, mark: &Mark<'t>, mut at: Location) -> Result<Location, Halt> {
    let Some(end) = named::location(run, mark, "end") else {
        return Ok(at);
    };
    if end.uri != at.uri {
        let path = protocol::path_of(&at.uri).unwrap_or_default();
        let base = path.rsplit('/').next().unwrap_or_default();
        return Err(Halt::Error(format!(
            "end marker is in a different file ({base})"
        )));
    }
    at.range.end = end.range.end;
    Ok(at)
}

/// `@codeaction(location, kind, end=location, diag=regexp, ...)` asks for
/// the one code action of a kind at a place, and checks what exactly one
/// of these named arguments says: `edit=golden` the changes it makes, as
/// diffs; `result=golden` the files it leaves; `err=matcher` how it
/// fails; `title=matcher` its title; `action=golden` the action itself.
/// `answers=json` answers the questions of its command.
pub fn codeaction<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let at = args.location(run, mark)?;
    let kind = args.text(run)?;
    args.end()?;
    let set = CHECKS
        .iter()
        .filter(|name| mark.note.named_arg(name).is_some());
    let set: Vec<&str> = set.copied().collect();
    if set.len() != 1 {
        let (all, set) = (CHECKS.join(" "), set.join(" "));
        return Err(Halt::Error(format!(
            "need exactly one of [{all}] to be set, got [{set}]"
        )));
    }
    let at = span(run, mark, at)?;
    let wanted = Wanted {
        edit: named::ident(run, mark, "edit"),
        result: named::ident(run, mark, "result"),
        action: named::ident(run, mark, "action"),
        error: named::matcher(run, mark, "err"),
        title: named::matcher(run, mark, "title"),
    };
    let diagnostic = match named::regex(run, mark, "diag") {
        Some(regex) => Some(claim(run, &at, regex, false)?.raw),
        None => None,
    };
    let action = match soft(action::resolve(run, &at, kind, diagnostic.as_ref()))? {
        Ok(action) => action,
        Err(error) => return failed(run, mark, wanted.error, ["resolveCodeAction", &error]),
    };
    if !wanted.title.is_empty() {
        args::check(run, mark, wanted.title, wire::text(&action, "title"));
        return Ok(());
    }
    if !wanted.action.is_empty() {
        run.goldens.name(wanted.action);
        check_action(run, mark, &action, wanted.action);
        return Ok(());
    }
    let made = match soft(action::apply(run, mark, &action))? {
        Ok(made) => made,
        Err(error) => return failed(run, mark, wanted.error, ["codeAction", &error]),
    };
    let changed = changes::changed_files(run, &made).map_err(|halt| match halt {
        Halt::Error(error) => Halt::Error(format!("changedFiles failed: {error}")),
        fatal @ Halt::Fatal(_) => fatal,
    })?;
    check(run, mark, &wanted, &changed)
}

/// Checks the files a code action changed as the marker asks.
fn check<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    wanted: &Wanted<'t>,
    changed: &[Changed],
) -> Result<(), Halt> {
    if !wanted.edit.is_empty() {
        run.goldens.name(wanted.edit);
        return check_diffs(run, mark, changed, wanted.edit);
    }
    if !wanted.result.is_empty() {
        run.goldens.name(wanted.result);
        check_changed_files(run, mark, changed, wanted.result);
        return Ok(());
    }
    if wanted.error.is_empty() {
        // Upstream panics: the one check the marker names has no value.
        return Err(Halt::Error("the marker checks nothing".to_owned()));
    }
    args::check_error(run, mark, wanted.error, Ok(()));
    Ok(())
}

/// The first two arguments of a marker that fixes a diagnostic: where the
/// diagnostic starts, and what its message matches.
struct Fix<'t> {
    at: Location,
    message: &'t Regex,
}

/// The arguments of a marker that fixes a diagnostic.
fn fix<'t>(run: &Run<'_>, mark: &Mark<'_>, args: &mut Args<'t>) -> Result<Fix<'t>, Halt> {
    let at = args.location(run, mark)?;
    let message = args.regex(run)?;
    Ok(Fix { at, message })
}

/// Claims the diagnostic and makes the changes of the one quick fix the
/// server offers for it.
fn fixed(run: &mut Run<'_>, mark: &Mark<'_>, fix: Fix<'_>) -> Result<Rewritten, Halt> {
    let start = fix.at.range.start;
    let range = Range { start, end: start };
    let at = Location { range, ..fix.at };
    let diagnostic = claim(run, &at, fix.message, false)?;
    let range = diagnostic.range;
    let at = Location { range, ..at };
    let action = match soft(action::resolve(run, &at, "quickfix", Some(&diagnostic.raw)))? {
        Ok(action) => action,
        Err(error) => return Ok(Err(error)),
    };
    let made = match soft(action::apply(run, mark, &action))? {
        Ok(made) => made,
        Err(error) => return Ok(Err(error)),
    };
    soft(changes::changed_files(run, &made))
}

/// `@quickfix(location, regexp, golden)` claims a diagnostic as `@diag`
/// does, applies the one quick fix the server offers for it, and checks
/// the changes against the diffs in `@golden/file`.
pub fn quickfix<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let fix = fix(run, mark, args)?;
    let id = args.golden(run)?;
    args.end()?;
    let changed = fixed(run, mark, fix)?.map_err(|error| {
        Halt::Error(format!(
            "quickfix failed: {error}. (Use @quickfixerr for expected errors.)"
        ))
    })?;
    check_diffs(run, mark, &changed, id)
}

/// `@quickfixerr(location, regexp, matcher)` checks that the quick fix
/// for a diagnostic fails, and how.
pub fn quickfixerr<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let fix = fix(run, mark, args)?;
    let matcher = args.matcher(run)?;
    args.end()?;
    let answer = fixed(run, mark, fix)?;
    args::check_error(run, mark, matcher, answer);
    Ok(())
}
