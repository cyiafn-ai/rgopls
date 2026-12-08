//! `codelenses`, which checks the code lenses of a file against the
//! `codelens` notes of the file.

use json::Value;
use protocol::Range;

use crate::args::Args;
use crate::named;
use crate::outcome::Halt;
use crate::ranges::document;
use crate::run::{Mark, Run};
use crate::wire::{self, member, text};

/// A code lens, as far as the marker looks at it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Lens {
    range: Range,
    title: String,
}

impl Lens {
    /// The lens as Go's `%v` writes the struct.
    fn go_value(&self) -> String {
        format!("{{{} {}}}", crate::locate::go_range(self.range), self.title)
    }
}

/// The lens that a `@codelens(location, title)` note wants.
fn wanted<'t>(run: &Run<'t>, note: &Mark<'t>) -> Result<Lens, Halt> {
    let mut args = Args::new(note.note, 0);
    let location = args.location(run, note)?;
    let title = args.text(run)?.to_owned();
    args.end()?;
    Ok(Lens {
        range: location.range,
        title,
    })
}

/// Takes the notes named `name` in the file of `mark` out of the notes
/// that no marker has used: upstream's `consumeExtraNotes`.
fn consume<'t>(run: &mut Run<'t>, mark: &Mark<'t>, name: &str) -> Vec<Mark<'t>> {
    let wanted = |note: &Mark<'_>| note.file.name == mark.file.name && note.note.name == name;
    let (taken, left) = run.extra.iter().partition(|note| wanted(note));
    run.extra = left;
    taken
}

/// `@codelenses()` checks that the server gives the file of the note
/// the code lenses that its `@codelens(location, title)` notes say, and
/// no others.
pub fn codelenses<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    args.end()?;
    let params = Value::from([("textDocument", document(run, mark))]);
    let answer = run.call("textDocument/codeLens", &params)?;
    let answer = answer.map_err(Halt::Fatal)?;
    let lens = |lens: &Value<'_>| Lens {
        range: lens
            .get("range")
            .and_then(wire::range_of)
            .unwrap_or_default(),
        title: member(lens, "command")
            .map_or("", |command| text(command, "title"))
            .to_owned(),
    };
    let lenses = answer.as_array().unwrap_or_default().iter();
    let mut got: Vec<Lens> = lenses.map(lens).collect();
    let mut want = Vec::new();
    for note in consume(run, mark, "codelens") {
        named::unexpected(run, &note, &[]);
        match wanted(run, &note) {
            Ok(lens) => want.push(lens),
            Err(Halt::Error(error)) => run.error(&note, &error),
            Err(fatal @ Halt::Fatal(_)) => return Err(fatal),
        }
    }
    got.sort();
    want.sort();
    if got != want {
        let shown = |lenses: &[Lens]| {
            let shown: Vec<String> = lenses.iter().map(Lens::go_value).collect();
            shown.join(" ")
        };
        let (want, got) = (shown(&want), shown(&got));
        run.error(
            mark,
            &format!("codelenses: unexpected diff (-want +got):\nwant: {want}\ngot:  {got}"),
        );
    }
    Ok(())
}
