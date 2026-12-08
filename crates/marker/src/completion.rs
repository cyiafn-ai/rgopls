//! The markers about completion: `item`, `complete`, `rank`, `snippet`
//! and `acceptcompletion`.

use gosyntax::literal::quote;
use json::Value;
use protocol::{Location, Mapper, TextEdit};

use crate::args::Args;
use crate::changes::Changed;
use crate::flags::Switch;
use crate::navigate::place;
use crate::outcome::Halt;
use crate::rewrite::check_changed_files;
use crate::run::{Bound, Item, Mark, Run};
use crate::wire::{self, member, text};

/// The kind of a completion item that is a keyword.
const KEYWORD: i64 = 14;

/// What upstream calls the kinds of completion items, from kind 1 on.
const KINDS: [&str; 25] = [
    "text",
    "method",
    "func",
    "constructor",
    "field",
    "var",
    "type",
    "interface",
    "package",
    "property",
    "unit",
    "value",
    "enum",
    "keyword",
    "snippet",
    "color",
    "file",
    "reference",
    "folder",
    "enumMember",
    "const",
    "struct",
    "event",
    "operator",
    "typeParam",
];

/// The names of Go 1.27's universe, sorted: what `types.Universe` holds.
const UNIVERSE: [&str; 44] = [
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "iota",
    "len",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

/// `@item(name, label, detail, kind, documentation)` binds a name to
/// what a completion item should be. All but the label may be left out.
pub fn item<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<Bound, Halt> {
    let label = args.text(run)?.to_owned();
    let other = args.texts(run)?;
    if other.len() > 3 {
        run.error(mark, "too many arguments to @item: expect at most 4");
    }
    let part = |at: usize| other.get(at).copied().unwrap_or_default().to_owned();
    Ok(Bound::Item(Item {
        label,
        detail: part(0),
        kind: part(1),
        documentation: part(2),
    }))
}

/// What the server answers when it is asked to complete at the start of
/// `src`: upstream's `Env.Completion`, which ends the test when it
/// fails.
fn ask(run: &mut Run<'_>, src: &Location) -> Result<Value<'static>, Halt> {
    let mut params = place(src, src.range);
    if let Some(members) = params.as_object_mut() {
        members.insert("context", Value::from([("triggerKind", Value::from(0))]));
    }
    let list = run.call("textDocument/completion", &params)?;
    let list = list.map_err(Halt::Fatal)?;
    wire::fit(&list, "protocol.CompletionList")
        .map_err(|error| Halt::Fatal(format!("unmarshaling result: {error}")))?;
    if list.is_null() {
        // Upstream panics.
        return Err(Halt::Fatal("the server completed with null".to_owned()));
    }
    Ok(list)
}

/// The items of an answer.
fn listed<'v>(list: &'v Value<'static>) -> &'v [Value<'static>] {
    let items = list.get("items").and_then(Value::as_array);
    items.unwrap_or_default()
}

/// The kind of an item, which is 0 when it has none.
fn kind(item: &Value<'_>) -> i64 {
    item.get("kind").and_then(Value::as_i64).unwrap_or_default()
}

/// The items of an answer without the keywords and without the names of
/// Go's universe, shadowed or not, unless the flags of the test keep
/// them: upstream's `filterBuiltinsAndKeywords`.
fn kept<'v>(run: &Run<'_>, list: &'v Value<'static>) -> Vec<&'v Value<'static>> {
    let flags = &run.test.flags;
    let keywords = flags.is_on(Switch::FilterKeywords);
    let builtins = flags.is_on(Switch::FilterBuiltins);
    let keep = |item: &&Value<'_>| {
        let keyword = keywords && kind(item) == KEYWORD;
        let builtin = builtins && UNIVERSE.binary_search(&text(item, "label")).is_ok();
        !keyword && !builtin
    };
    listed(list).iter().filter(keep).collect()
}

/// `@rank(location, label, ...)` checks that the labels are among the
/// completions at a place, in that order. A label after `!` must not be
/// there. A name that `@item` bound stands for its label.
pub fn rank<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let src = args.location(run, mark)?;
    let labels = args.labels(run)?;
    let (unwanted, wanted): (Vec<&str>, Vec<&str>) = labels
        .iter()
        .map(String::as_str)
        .partition(|label| label.starts_with('!'));
    let list = ask(run, &src)?;
    let mut got = Vec::new();
    for item in listed(&list) {
        let label = text(item, "label");
        if wanted.contains(&label) {
            got.push(label);
        }
        if unwanted
            .iter()
            .any(|no| no.strip_prefix('!') == Some(label))
        {
            run.error(mark, &format!("got unwanted completion: {label}"));
        }
    }
    if got != wanted {
        run.error(
            mark,
            &format!(
                "completion rankings do not match (-want +got):\nwant {wanted:?}\ngot  {got:?}"
            ),
        );
    }
    Ok(())
}

/// The new text of the edit of an item, which is empty without an edit.
fn new_text<'v>(item: &'v Value<'_>) -> &'v str {
    item.get("textEdit")
        .map_or("", |edit| text(edit, "newText"))
}

/// `@snippet(location, label, text)` checks the text that the completion
/// with a label would insert at a place.
pub fn snippet<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let src = args.location(run, mark)?;
    let label = args.label(run)?;
    let want = args.text(run)?;
    args.end()?;
    let list = ask(run, &src)?;
    let items = kept(run, &list);
    let Some(found) = items.iter().find(|item| text(item, "label") == label) else {
        let all: Vec<&str> = items.iter().map(|item| text(item, "label")).collect();
        let all = all.join(" ");
        return Err(Halt::Error(format!(
            "no completion item found matching {label} (got: [{all}])"
        )));
    };
    let got = new_text(found);
    if got != want {
        let (got, want) = (quote(got), quote(want));
        return Err(Halt::Error(format!(
            "snippets do not match: got:\n{got}\nwant:\n{want}"
        )));
    }
    Ok(())
}

/// What upstream compares of a completion item. Documentation that is
/// marked up loses the white space around it.
fn simplified(item: &Value<'_>) -> Item {
    let kind = kind(item);
    let name = usize::try_from(kind - 1).ok().and_then(|at| KINDS.get(at));
    let name = name.map_or_else(
        || format!("CompletionItemKind({kind})"),
        |name| (*name).to_owned(),
    );
    let documentation = match member(item, "documentation") {
        Some(Value::String(plain)) => plain.as_ref(),
        Some(marked) => text(marked, "value").trim(),
        None => "",
    };
    Item {
        label: text(item, "label").to_owned(),
        detail: text(item, "detail").to_owned(),
        kind: name,
        documentation: documentation.to_owned(),
    }
}

/// `@complete(location, item, ...)` checks that the completions at a
/// place are the items named, which `@item` bound. What an item leaves
/// out is not compared.
pub fn complete<'t>(run: &mut Run<'t>, mark: &Mark<'t>, args: &mut Args<'t>) -> Result<(), Halt> {
    let src = args.location(run, mark)?;
    let want = args.items(run)?;
    let list = ask(run, &src)?;
    let mut got: Vec<Item> = kept(run, &list).into_iter().map(simplified).collect();
    for (got, want) in got.iter_mut().zip(&want) {
        let pairs = [
            (&mut got.detail, &want.detail),
            (&mut got.kind, &want.kind),
            (&mut got.documentation, &want.documentation),
        ];
        for (got, want) in pairs {
            if want.is_empty() {
                got.clear();
            }
        }
    }
    if got != want {
        let shown = |items: &[Item]| {
            let shown: Vec<String> = items.iter().map(Item::go_value).collect();
            shown.join("\n  ")
        };
        let (want, got) = (shown(&want), shown(&got));
        run.error(
            mark,
            &format!(
                "Completion(...) returned unexpected results (-want +got):\nwant:\n  {want}\ngot:\n  {got}"
            ),
        );
    }
    Ok(())
}

/// The edit that accepting an item makes where the editor inserts and
/// does not replace: upstream's `SelectCompletionTextEdit`. Go reads any
/// edit as one with a range to insert at and a range to replace, so an
/// edit with one range is made at the start of the file.
fn insertion<'v>(item: &'v Value<'_>) -> Result<TextEdit<'v>, Halt> {
    let Some(edit) = member(item, "textEdit") else {
        // Upstream panics.
        return Err(Halt::Error(
            "Completion(...) did not return a valid edit: the item has none".to_owned(),
        ));
    };
    let range = edit.get("insert").and_then(wire::range_of);
    Ok(TextEdit {
        range: range.unwrap_or_default(),
        new_text: text(edit, "newText"),
    })
}

/// `@acceptcompletion(location, label, golden)` accepts the completion
/// with a label at a place, and checks what the file of the note then
/// holds against `@golden/file`.
pub fn acceptcompletion<'t>(
    run: &mut Run<'t>,
    mark: &Mark<'t>,
    args: &mut Args<'t>,
) -> Result<(), Halt> {
    let src = args.location(run, mark)?;
    let label = args.text(run)?;
    let id = args.golden(run)?;
    args.end()?;
    let list = ask(run, &src)?;
    let Some(selected) = listed(&list)
        .iter()
        .find(|item| text(item, "label") == label)
    else {
        let label = quote(label);
        return Err(Halt::Error(format!(
            "Completion(...) did not return an item labeled {label}"
        )));
    };
    let mut edits = vec![insertion(selected)?];
    if let Some(more) = selected.get("additionalTextEdits") {
        edits.extend(wire::text_edits(more));
    }
    let name = &*mark.file.name;
    let Some(content) = run.editor.buffer(name) else {
        return Err(Halt::Fatal(format!(
            "failed to get mapper for current mark: buffer {} is not open",
            quote(name)
        )));
    };
    let patched = protocol::apply_text_edits(&Mapper::new(content), &edits);
    let patched =
        patched.map_err(|error| Halt::Error(format!("ApplyProtocolEdits failed: {error}")))?;
    let changed = [Changed {
        name: name.to_owned(),
        content: patched,
    }];
    check_changed_files(run, mark, &changed, id);
    Ok(())
}
