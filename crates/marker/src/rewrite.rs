//! The markers that check what the server would change in the files:
//! `rename`, `renameerr`, `preparerename` and `format`.

use std::fs;
use std::io;
use std::path::Path;

use json::Value;
use protocol::{Mapper, Range};

use crate::args::{self, Args};
use crate::changes::{self, Changed};
use crate::golden;
use crate::locate;
use crate::named;
use crate::navigate::place;
use crate::outcome::{Halt, soft};
use crate::patch;
use crate::run::{Mark, Run};
use crate::wire;

/// What the file `name` holds as the editor sees it: what is open there,
/// or else what is on disk, or nothing for a file that is not there.
/// Upstream's `FileContent`.
fn file_content(run: &Run<'_>, name: &str) -> Result<Vec<u8>, Halt> {
    if let Some(content) = run.editor.buffer(name) {
        return Ok(content.to_vec());
    }
    match fs::read(Path::new(&run.workdir).join(name)) {
        Ok(content) => Ok(content),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(Halt::Fatal(format!("{name}: {error}"))),
    }
}

/// Reports each file that `@id` expects a change to and that no change
/// touched.
fn unmet(run: &mut Run<'_>, mark: &Mark<'_>, changed: &[Changed], id: &str) {
    let test = run.test;
    for (path, want) in test.goldens(id) {
        if changed.iter().all(|changed| changed.name != path) {
            golden::get(run, id, path, b"");
            let (marker, want) = (&mark.note.name, String::from_utf8_lossy(want));
            let message = format!("{marker}: missing change to file {path}; want:\n{want}");
            run.error(mark, &message);
        }
    }
}

/// Checks that the unified diff in `@id/name` makes of each changed file
/// what the changes made of it: upstream's `checkDiffs`. How the diff is
/// written is not checked.
pub fn check_diffs(
    run: &mut Run<'_>,
    mark: &Mark<'_>,
    changed: &[Changed],
    id: &str,
) -> Result<(), Halt> {
    let marker = &mark.note.name;
    for Changed { name, content } in changed {
        let before = file_content(run, name)?;
        let diff = patch::unified(&before, content);
        let shown = String::from_utf8_lossy(&diff);
        let Some(expected) = golden::get(run, id, name, &diff) else {
            return Err(Halt::Error(format!(
                "{marker}: unexpected change to file {name}; got diff:\n{shown}"
            )));
        };
        let want = patch::apply(expected, &before).unwrap_or_else(|error| {
            let header = if diff.is_empty() { "" } else { patch::HEADER };
            let message = format!(
                "in @{marker} golden section {name}: {error}; actual diff:\n{header}{shown}"
            );
            run.error(mark, &message);
            Vec::new()
        });
        if *content != want {
            let (got, want) = (
                String::from_utf8_lossy(content),
                String::from_utf8_lossy(&want),
            );
            run.error(mark, &format!("{marker}: got:\n{got}\nwant:\n{want}"));
        }
    }
    unmet(run, mark, changed, id);
    Ok(())
}

/// Checks that each changed file holds what `@id/name` holds: upstream's
/// `checkChangedFiles`.
pub fn check_changed_files(run: &mut Run<'_>, mark: &Mark<'_>, changed: &[Changed], id: &str) {
    let marker = &mark.note.name;
    for Changed { name, content } in changed {
        let got = String::from_utf8_lossy(content);
        let Some(expected) = golden::get(run, id, name, content) else {
            let message = format!("{marker}: unexpected change to file {name}; got:\n{got}");
            run.error(mark, &message);
            continue;
        };
        if expected != content {
            let diff = patch::unified(expected, content);
            let (want, diff) = (
                String::from_utf8_lossy(expected),
                String::from_utf8_lossy(&diff),
            );
            run.error(
                mark,
                &format!(
                    "{marker}: wrong file content for {name}:\n-- got --\n{got}\n-- want --\n{want}\n-- diff --\n--- want\n+++ got\n{diff}"
                ),
            );
        }
    }
    unmet(run, mark, changed, id);
}

/// The files a request would change, or why it would not.
pub type Rewritten = Result<Vec<Changed>, String>;

/// The first two arguments of a marker that renames, a place and a new
/// name, as the parameters of the request.
fn renaming(run: &Run<'_>, mark: &Mark<'_>, args: &mut Args<'_>) -> Result<Value<'static>, Halt> {
    let source = args.location(run, mark)?;
    let new_name = args.text(run)?;
    let mut params = place(&source, source.range);
    if let Some(params) = params.as_object_mut() {
        params.insert("newName", new_name.to_owned().into());
    }
    Ok(params)
}

/// What a rename would make of the files: upstream's `rename`. The
/// server is asked directly, without the `textDocument/prepareRename` an
/// editor sends first.
fn renamed(run: &mut Run<'_>, params: &Value<'_>) -> Result<Rewritten, Halt> {
    let result = match run.call("textDocument/rename", params)? {
        Ok(result) => result,
        Err(error) => return Ok(Err(error)),
    };
    let changes = result.get("documentChanges").and_then(Value::as_array);
    soft(changes::changed_files(run, changes.unwrap_or_default()))
}

/// `@rename(location, new_name, golden)` checks what a rename changes
/// against the diffs in `@golden/file`.
pub fn rename<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let params = renaming(run, mark, args)?;
    let id = args.golden(run)?;
    args.end()?;
    let changed = renamed(run, &params)?.map_err(|error| {
        Halt::Error(format!(
            "rename failed: {error}. (Use @renameerr for expected errors.)"
        ))
    })?;
    check_diffs(run, mark, &changed, id)
}

/// `@renameerr(location, new_name, matcher)` checks that a rename fails,
/// and how.
pub fn renameerr<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let params = renaming(run, mark, args)?;
    let matcher = args.matcher(run)?;
    args.end()?;
    let answer = renamed(run, &params)?;
    args::check_error(run, mark, matcher, answer);
    Ok(())
}

/// `@preparerename(location, placeholder, span=location)` checks what
/// the server says a rename at a place would rename: the text, and with
/// `span` where it is. An empty placeholder wants no rename there.
pub fn preparerename<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let source = args.location(run, mark)?;
    let placeholder = args.text(run)?;
    args.end()?;
    let answer = run.call("textDocument/prepareRename", &place(&source, source.range))?;
    let answer = answer.map_err(Halt::Fatal)?;
    wire::fit(&answer, "protocol.PrepareRenamePlaceholder")
        .map_err(|error| Halt::Fatal(format!("unmarshaling result: {error}")))?;
    let got = answer.as_object().map(|_| {
        let range = answer.get("range").and_then(wire::range_of);
        (
            range.unwrap_or_default(),
            wire::text(&answer, "placeholder"),
        )
    });
    let shown = |(range, text): (Range, &str)| format!("&{{{} {text}}}", locate::go_range(range));
    if placeholder.is_empty() {
        if let Some(got) = got {
            let got = shown(got);
            run.error(mark, &format!("PrepareRename(...) = {got}, want nil"));
        }
        return Ok(());
    }
    let span = named::place(run, mark, "span");
    let got = match (got, &span) {
        // Upstream panics.
        (None, None) => return Err(Halt::Error("the server prepares no rename".to_owned())),
        (Some((_, text)), None) => Some((Range::default(), text)),
        (got, Some(_)) => got,
    };
    let want = (
        span.map_or_else(Range::default, |span| span.range),
        placeholder,
    );
    if got != Some(want) {
        let (want, got) = (shown(want), got.map_or_else(|| "<nil>".to_owned(), shown));
        run.error(
            mark,
            &format!("mismatching PrepareRename result:\nwant: {want}\ngot:  {got}"),
        );
    }
    Ok(())
}

/// `@format(golden)` checks the file of the marker as the server formats
/// it, or the error of the server and a newline when it does not.
pub fn format<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let id = args.golden(run)?;
    args.end()?;
    let name = &*mark.file.name;
    let options = Value::from([("tabSize", 0.into()), ("insertSpaces", false.into())]);
    let params = Value::from([
        ("textDocument", wire::document(&run.editor.uri(name))),
        ("options", options),
    ]);
    let got = match run.call("textDocument/formatting", &params)? {
        Ok(edits) => {
            let content = run.editor.buffer(name).unwrap_or_default();
            let formatted =
                protocol::apply_text_edits(&Mapper::new(content), &wire::text_edits(&edits));
            formatted.map_err(|error| Halt::Error(format!("ApplyProtocolEdits failed: {error}")))?
        }
        Err(error) => format!("{error}\n").into_bytes(),
    };
    golden::compare(run, mark, id, "", &got);
    Ok(())
}
