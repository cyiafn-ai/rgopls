//! The markers that list symbols: `symbol` for those of a file and
//! `workspacesymbol` for those a query finds.

use gosyntax::literal::quote;
use json::Value;

use crate::args::Args;
use crate::golden;
use crate::locate;
use crate::outcome::Halt;
use crate::ranges::{self, Whole};
use crate::run::{Mark, Run};
use crate::wire::{self, text};

/// What the protocol calls the kinds of symbols, from kind 1 on.
const KINDS: [&str; 26] = [
    "File",
    "Module",
    "Namespace",
    "Package",
    "Class",
    "Method",
    "Property",
    "Field",
    "Constructor",
    "Enum",
    "Interface",
    "Function",
    "Variable",
    "Constant",
    "String",
    "Number",
    "Boolean",
    "Array",
    "Object",
    "Key",
    "Null",
    "EnumMember",
    "Struct",
    "Event",
    "Operator",
    "TypeParameter",
];

/// The kind of `symbol` as Go writes it: its name, or the number of a
/// kind that has none.
fn kind(symbol: &Value<'_>) -> String {
    let number = symbol.get("kind").and_then(Value::as_i64).unwrap_or(0);
    let name = usize::try_from(number - 1)
        .ok()
        .and_then(|at| KINDS.get(at));
    name.map_or_else(
        || format!("SymbolKind({number})"),
        |name| (*name).to_owned(),
    )
}

/// Adds a line for `symbol`, which is at `path` in the tree of symbols,
/// and one for each symbol below it: the names on the path, the detail,
/// and the lines the symbol spans past its first.
fn outline(symbol: &Value<'_>, path: &mut Vec<String>, lines: &mut Vec<String>) {
    let detail = quote(text(symbol, "detail"));
    let range = symbol.get("range").and_then(wire::range_of);
    let range = range.unwrap_or_default();
    // Go counts without a sign.
    let spans = match range.end.line.wrapping_sub(range.start.line) {
        0 => String::new(),
        more => format!(" +{more} lines"),
    };
    lines.push(format!("{} {detail}{spans}", path.join(".")));
    let children = symbol.get("children").and_then(Value::as_array);
    for child in children.unwrap_or_default() {
        path.push(text(child, "name").to_owned());
        outline(child, path, lines);
        path.pop();
    }
}

/// `@symbol(golden)` checks the tree of symbols of the file of the note,
/// a line a symbol and the lines sorted.
pub fn symbol<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let Whole { id, answer } = ranges::ask(run, mark, args, "textDocument/documentSymbol")?;
    let answer =
        answer.map_err(|error| Halt::Error(format!("DocumentSymbol request failed: {error}")))?;
    let mut lines = Vec::new();
    for symbol in answer.as_array().unwrap_or_default() {
        if symbol.as_object().is_none() {
            // Upstream panics.
            return Err(Halt::Error("a document symbol is no object".to_owned()));
        }
        if symbol.get("location").is_some() {
            run.error(mark, "fake Editor doesn't support SymbolInformation");
        } else {
            outline(
                symbol,
                &mut vec![text(symbol, "name").to_owned()],
                &mut lines,
            );
        }
    }
    lines.sort();
    // A line end after the last line too, when there is one.
    lines.push(String::new());
    let got = lines.join("\n");
    let name = &mark.note.name;
    let Some(want) = golden::get(run, id, "", got.as_bytes()) else {
        run.error(mark, &format!("{name}: missing golden file @{id}"));
        return Ok(());
    };
    if want != got.as_bytes() {
        let want = String::from_utf8_lossy(want);
        run.error(
            mark,
            &format!("{name}: unexpected output: got:\n{got}\nwant:\n{want}"),
        );
    }
    Ok(())
}

/// `@workspacesymbol(query, golden)` checks the symbols the server finds
/// for a query: where each is, its name and its kind.
pub fn workspacesymbol<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let query = args.text(run)?;
    let id = args.golden(run)?;
    args.end()?;
    let params = Value::from([("query", query.to_owned().into())]);
    let answer = run.call("workspace/symbol", &params)?;
    let answer = answer.map_err(|error| {
        let query = quote(query);
        Halt::Error(format!("Symbol({query}) failed: {error}"))
    })?;
    let mut got = Vec::new();
    for symbol in answer.as_array().unwrap_or_default() {
        let location = symbol.get("location").and_then(wire::location_of);
        let place = locate::for_golden(run, &location.unwrap_or_default());
        got.push(format!(
            "{place} {} {}\n",
            text(symbol, "name"),
            kind(symbol)
        ));
    }
    golden::compare(run, mark, id, "", got.concat().as_bytes());
    Ok(())
}
