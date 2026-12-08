//! The markers that write what the server says of a whole file down
//! and compare it with expected output: `foldingrange`,
//! `selectionrange`, `inlayhints` and `documentlink`.

use gosyntax::literal::{quote, quote_bytes};
use json::Value;
use protocol::{EditError, Location, Mapper, Position, Range, TextEdit};

use crate::args::Args;
use crate::golden;
use crate::locate;
use crate::outcome::Halt;
use crate::run::{Answer, Mark, Run};
use crate::wire::{self, text};

/// The parameters that name the file of `mark`.
pub fn document(run: &Run<'_>, mark: &Mark<'_>) -> Value<'static> {
    wire::document(&run.editor.uri(&mark.file.name))
}

/// What a marker about a whole file starts with: the id of the expected
/// output that is its one argument, and what the server answers.
pub struct Whole<'t> {
    pub id: &'t str,
    pub answer: Answer,
}

/// Reads the one argument of a marker about a whole file and asks the
/// server `method` about the file of `mark`.
pub fn ask<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
    method: &str,
) -> Result<Whole<'t>, Halt> {
    let id = args.golden(run)?;
    args.end()?;
    let params = Value::from([("textDocument", document(run, mark))]);
    let answer = run.call(method, &params)?;
    Ok(Whole { id, answer })
}

/// The file of `mark` with each of `tags` put in at its position.
fn tagged(
    run: &Run<'_>,
    mark: &Mark<'_>,
    tags: &[(Position, String)],
) -> Result<Vec<u8>, EditError> {
    let mut edits = Vec::with_capacity(tags.len());
    for (at, tag) in tags {
        let range = Range {
            start: *at,
            end: *at,
        };
        edits.push(TextEdit {
            range,
            new_text: tag,
        });
    }
    protocol::apply_text_edits(&Mapper::new(content(run, mark)), &edits)
}

/// What the editor has open for the file of `mark`.
fn content<'r>(run: &'r Run<'_>, mark: &Mark<'_>) -> &'r [u8] {
    run.editor.buffer(&mark.file.name).unwrap_or_default()
}

/// The position that a folding range has under the keys of a line and a
/// character. Upstream panics when the server left one out.
fn corner(range: &Value<'_>, keys: [&str; 2]) -> Result<Position, Halt> {
    let number = |key| {
        let number = range.get(key).and_then(Value::as_i64);
        let number = number.and_then(|number| u32::try_from(number).ok());
        number.ok_or_else(|| Halt::Error(format!("a folding range has no {key}")))
    };
    let [line, character] = keys;
    Ok(Position {
        line: number(line)?,
        character: number(character)?,
    })
}

/// `@foldingrange(golden)` checks the file of the note with a tag at
/// each end of every folding range.
pub fn foldingrange<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let Whole { id, answer } = ask(run, mark, args, "textDocument/foldingRange")?;
    let answer = answer.map_err(|error| Halt::Error(format!("foldingRange failed: {error}")))?;
    let mut tags = Vec::new();
    for (number, range) in answer.as_array().unwrap_or_default().iter().enumerate() {
        let kind = quote(text(range, "kind"));
        let start = corner(range, ["startLine", "startCharacter"])?;
        let end = corner(range, ["endLine", "endCharacter"])?;
        tags.push((start, format!("<{number} kind={kind}>")));
        tags.push((end, format!("</{number}>")));
    }
    let got = tagged(run, mark, &tags);
    let got = got.map_err(|error| Halt::Error(format!("ApplyProtocolEdits failed: {error}")))?;
    let want = golden::get(run, id, "", &got).unwrap_or_default();
    if want != got {
        let (got, want) = (String::from_utf8_lossy(&got), String::from_utf8_lossy(want));
        run.error(
            mark,
            &format!("foldingRange mismatch:\ngot:\n{got}\nwant:\n{want}"),
        );
    }
    Ok(())
}

/// One line for a selection range: the range, and the text it holds with
/// the middle left out when that is long.
fn selected(mapper: &Mapper<'_>, range: Range) -> Result<String, Halt> {
    let offsets = mapper.range_offsets(range);
    let (start, end) =
        offsets.map_err(|error| Halt::Error(format!("RangeOffsets failed: {error}")))?;
    let held = mapper.content().get(start..end).unwrap_or_default();
    let snippet = match (held.first_chunk::<15>(), held.last_chunk::<15>()) {
        (Some(first), Some(last)) if held.len() >= 30 => [first, b"...".as_slice(), last].concat(),
        _ => held.to_vec(),
    };
    // A long text may be cut inside a character.
    let lines: Vec<&[u8]> = snippet.split(|byte| *byte == b'\n').collect();
    let snippet = quote_bytes(&lines.join(b"\\n".as_slice()));
    Ok(format!("\n\t{} {snippet}", locate::go_range(range)))
}

/// `@selectionrange(location, golden)` checks the ranges the server
/// selects around the start of a place, from the smallest out.
pub fn selectionrange<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let location = args.location(run, mark)?;
    let id = args.golden(run)?;
    args.end()?;
    let positions = vec![wire::position(location.range.start)];
    let params = Value::from([
        ("textDocument", document(run, mark)),
        ("positions", positions.into()),
    ]);
    let answer = run.call("textDocument/selectionRange", &params)?;
    let answer = answer.map_err(|error| Halt::Error(format!("SelectionRange failed: {error}")))?;
    let mapper = Mapper::new(content(run, mark));
    let mut got = Vec::new();
    for (number, innermost) in answer.as_array().unwrap_or_default().iter().enumerate() {
        got.push(format!("Ranges {number}:"));
        let mut around = Some(innermost);
        while let Some(range) = around {
            let held = range.get("range").and_then(wire::range_of);
            got.push(selected(&mapper, held.unwrap_or_default())?);
            around = wire::member(range, "parent");
        }
        got.push("\n".to_owned());
    }
    golden::compare(run, mark, id, "", got.concat().as_bytes());
    Ok(())
}

/// `@inlayhints(golden)` checks the file of the note with every inlay
/// hint of the server written where it shows.
pub fn inlayhints<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let id = args.golden(run)?;
    args.end()?;
    // Upstream asks about no range at all, which gopls takes for all.
    let params = Value::from([
        ("textDocument", document(run, mark)),
        ("range", wire::range(Range::default())),
    ]);
    let answer = run.call("textDocument/inlayHint", &params)?;
    let answer = answer.map_err(Halt::Fatal)?;
    let mut tags = Vec::new();
    for hint in answer.as_array().unwrap_or_default() {
        let at = hint.get("position").and_then(wire::position_of);
        // Upstream panics on a hint without a label.
        let label = hint.get("label").and_then(|parts| parts.at(0));
        let label = label.ok_or_else(|| Halt::Error("an inlay hint has no label".to_owned()))?;
        let pad = |key| {
            if hint.get(key).and_then(Value::as_bool) == Some(true) {
                " "
            } else {
                ""
            }
        };
        let (left, right) = (pad("paddingLeft"), pad("paddingRight"));
        let tag = format!("<{left}{}{right}>", text(label, "value"));
        tags.push((at.unwrap_or_default(), tag));
    }
    let got = tagged(run, mark, &tags);
    let got = got.map_err(|error| Halt::Error(format!("ApplyProtocolEdits: {error}")))?;
    golden::compare(run, mark, id, "", &got);
    Ok(())
}

/// `@documentlink(golden)` checks the links of the file of the note:
/// where each is and where it leads.
pub fn documentlink<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let Whole { id, answer } = ask(run, mark, args, "textDocument/documentLink")?;
    let answer = answer.map_err(Halt::Fatal)?;
    let mut got = Vec::new();
    for link in answer.as_array().unwrap_or_default() {
        let range = link.get("range").and_then(wire::range_of);
        let range = range.unwrap_or_default();
        let Some(target) = wire::member(link, "target").and_then(Value::as_str) else {
            let range = locate::go_range(range);
            run.error(mark, &format!("{range}: nil link target"));
            continue;
        };
        let uri = run.editor.uri(&mark.file.name);
        let place = locate::for_golden(run, &Location { uri, range });
        got.push(format!("{place} {target}\n"));
    }
    golden::compare(run, mark, id, "", got.concat().as_bytes());
    Ok(())
}
