//! The decoder against Go: `seeds.tsv` holds parameters with what Go's
//! `json.Unmarshal` made of them, recorded by `tools/gofixtures`.

mod print;
mod values;

use std::collections::HashSet;

use crate::schema::{Shape, fields, kinds, roots};
use crate::{Failure, Stream, Tree, TypeId, decode};

/// What a decode came to, as the recorder writes it: `V` and the
/// value, `E` and Go's error, or `P` and Go's panic.
fn written(decoded: Result<Tree<'_>, Failure>) -> String {
    match decoded {
        Ok(tree) => {
            let mut out = String::from("V ");
            print::print(&mut out, tree.root());
            out
        }
        Err(Failure::Error(text)) => format!("E {text}"),
        Err(failure @ Failure::Panic) => format!("P {failure}"),
    }
}

/// What the decoder makes of `input`, the name of a type, a space and
/// the parameters. A plus sign after the name asks for the values of
/// a stream, a line for each, and an exclamation mark for the first
/// value of a stream.
fn answer(input: &[u8]) -> String {
    let space = input.iter().position(|&byte| byte == b' ');
    let (root, params) = input.split_at(space.unwrap_or(input.len()));
    let root = String::from_utf8_lossy(root);
    let params = params.get(1..).unwrap_or_default();
    let name = root.trim_end_matches(['+', '!']);
    let Some(kind) = TypeId::named(name) else {
        return format!("no type {root}");
    };
    if root.ends_with('+') {
        let lines: Vec<String> = Stream::new(kind, params).map(written).collect();
        lines.join("\n")
    } else if root.ends_with('!') {
        written(Stream::new(kind, params).value())
    } else {
        written(decode(kind, params))
    }
}

#[test]
fn the_seeds_decode_as_in_go() {
    let recorded = include_bytes!("seeds.tsv");
    assert_eq!(recorded::compare(recorded, answer), Ok(334));
}

#[test]
fn fixtures_decode_as_in_go() {
    let count = recorded::compare_file("LSPTYPES_GO_FIXTURES", answer).unwrap();
    assert!(count.is_none_or(|count| count > 1000), "{count:?}");
}

#[test]
fn every_place_in_the_table_holds_a_type() {
    let mut open = Vec::new();
    for (name, kind) in roots() {
        assert_eq!(TypeId::named(name), Some(kind));
        // The type of parameters has the name it is found by. The type
        // of an answer, or of what the go command prints, is a slice, a
        // pointer or a map, which Go gives none. Those are found by a
        // name with a dot, and so are the command and its arguments in
        // the data of a code action, which have their Go names.
        let short = kind.get().short();
        let wanted = match name {
            "Go.List" => "jsonPackage",
            "Go.ListM" => "ModuleJSON",
            "Data.Command" => "Command",
            "Args.ApplyFix" => "ApplyFixArgs",
            "Args.LSP" => "LSPArgs",
            _ if name.contains('.') => "",
            _ => name,
        };
        assert_eq!(short, wanted);
        open.push(kind);
    }
    assert_eq!(open.len(), 82);
    assert_eq!(TypeId::named("NoSuchParams"), None);
    let mut seen = HashSet::new();
    while let Some(kind) = open.pop() {
        if !seen.insert(kind) {
            continue;
        }
        assert_ne!(kind.get().name, "", "{kind:?}");
        open.extend(parts(kind));
    }
    assert_eq!(seen.len(), 430);
}

/// The types that the type `kind` is made of.
fn parts(kind: TypeId) -> Vec<TypeId> {
    let shape = kind.shape();
    let mut names = HashSet::new();
    let held = fields(shape.fields()).map(|field| {
        assert_ne!(field.name, "", "{kind:?}");
        // `decode::find` relies on it: no two fields of a struct
        // differ by case only.
        assert!(names.insert(field.name.to_lowercase()), "{kind:?}");
        field.kind
    });
    let mut parts: Vec<TypeId> = held.collect();
    match shape {
        Shape::Pointer(to) | Shape::Slice(to) => parts.push(to),
        Shape::Map(key, value) => parts.extend([key, value]),
        Shape::Union(places) => parts.extend(kinds(places)),
        Shape::Bool
        | Shape::Text
        | Shape::Int32
        | Shape::Uint32
        | Shape::Float64
        | Shape::Any
        | Shape::Raw
        | Shape::Uri
        | Shape::Time
        | Shape::Struct(_)
        | Shape::Change(_)
        | Shape::Replace(_) => {}
    }
    parts
}
