//! Times decoding the parameters of requests an editor sends, and prints
//! one line per case in the form of the `stopwatch` crate.
//!
//! The parameters are those of a hover request, of a completion item
//! that is resolved, of a code action request with 20 diagnostics, of an
//! `initialize` request with every client capability set
//! (`initialize.json`), and of a change notification that carries a Go
//! file of 1,500 functions. A `decode` case decodes parameters that are
//! already in memory, and its work is their bytes. A `retained` case is
//! the bytes of heap that the decoded value holds. The case `listed`
//! is what the `go` command prints instead: the package `net/http` as
//! `go list -json` writes it for gopls (`listed.json`), 200 times one
//! after the other, read as a stream.
//!
//! `tools/gobench` is the same program for Go's `encoding/json` with
//! gopls's types, with the same parameters and the same output.

use std::error::Error;
use std::fmt::{self, Write as _};
use std::hint::black_box;
use std::io::{self, Write as _};

use lsptypes::{Stream, TypeId, decode};

/// What an editor sends on every pause of the cursor.
const HOVER: &str =
    r#"{"textDocument":{"uri":"file:///w/a.go"},"position":{"line":2,"character":5}}"#;

/// A completion item that an editor asks to have resolved.
const ITEM: &str = r#"{"label":"Name7","kind":3,"detail":"func(x int) string","sortText":"00007","filterText":"Name7","insertTextFormat":2,"textEdit":{"range":{"start":{"line":10,"character":4},"end":{"line":10,"character":8}},"newText":"Name7(${1:x})"},"data":{"uri":"file:///w/a.go","index":7}}"#;

/// What a full editor sends first.
const INITIALIZE: &str = include_str!("initialize.json");

/// One package as `go list -json` prints it.
const LISTED: &str = include_str!("listed.json");

/// What an editor sends for an edit of a file with 1,500 functions, when
/// it sends whole files.
fn change() -> String {
    let mut file = String::new();
    json::write_str(&mut file, &stopwatch::go_file(1500));
    format!(
        r#"{{"textDocument":{{"uri":"file:///w/a.go","version":7}},"contentChanges":[{{"text":{file}}}]}}"#
    )
}

/// What an editor sends to ask for the code actions of a range that has
/// 20 diagnostics.
fn actions() -> Result<String, fmt::Error> {
    let mut text = String::from(
        r#"{"textDocument":{"uri":"file:///w/a.go"},"range":{"start":{"line":10,"character":0},"end":{"line":30,"character":0}},"context":{"only":["quickfix","source.organizeImports"],"triggerKind":1,"diagnostics":["#,
    );
    for index in 0..20 {
        if index > 0 {
            text.push(',');
        }
        let line = 10 + index;
        write!(
            text,
            r#"{{"range":{{"start":{{"line":{line},"character":4}},"end":{{"line":{line},"character":9}}}},"severity":1,"code":"UndeclaredName","codeDescription":{{"href":"https://pkg.go.dev/golang.org/x/tools/internal/typesinternal#UndeclaredName"}},"source":"compiler","message":"undefined: name{index}"}}"#
        )?;
    }
    text.push_str("]}}");
    Ok(text)
}

/// Times decoding `text` into the type with the Go name `root`, and
/// weighs what the decoded value holds.
fn measure(name: &str, root: &str, text: &str) -> Result<(), Box<dyn Error>> {
    let kind = TypeId::named(root).ok_or("no such type")?;
    let params = text.as_bytes();
    stopwatch::report(&format!("decode/{name}"), || {
        decode(kind, black_box(params)).map_or(0, |_| params.len())
    })?;
    let bytes = decode(kind, params)?.heap_bytes();
    let work = params.len();
    writeln!(
        io::stdout().lock(),
        "retained/{name}\t{bytes}\t{bytes}\t{bytes}\t{work}"
    )?;
    Ok(())
}

/// Times decoding `text`, packages that `go list` printed one after
/// the other, and weighs what the decoded packages hold together.
fn measure_stream(name: &str, text: &str) -> Result<(), Box<dyn Error>> {
    let kind = TypeId::named("Go.List").ok_or("no such type")?;
    let printed = text.as_bytes();
    let all = |printed| Stream::new(kind, printed).collect::<Result<Vec<_>, _>>();
    stopwatch::report(&format!("decode/{name}"), || {
        all(black_box(printed)).map_or(0, |_| printed.len())
    })?;
    let bytes: usize = all(printed)?.iter().map(lsptypes::Tree::heap_bytes).sum();
    let work = printed.len();
    writeln!(
        io::stdout().lock(),
        "retained/{name}\t{bytes}\t{bytes}\t{bytes}\t{work}"
    )?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    measure("hover", "HoverParams", HOVER)?;
    measure("item", "CompletionItem", ITEM)?;
    measure("actions", "CodeActionParams", &actions()?)?;
    measure("initialize", "ParamInitialize", INITIALIZE.trim())?;
    measure("change", "DidChangeTextDocumentParams", &change())?;
    measure_stream("listed", &LISTED.repeat(200))?;
    Ok(())
}
