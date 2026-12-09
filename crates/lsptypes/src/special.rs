//! The types that Go does not read by their shape alone: `any`, and
//! the types of gopls's that have a decoding method.

use std::borrow::Cow;
use std::mem;

use json::{Context, Cursor, Shape as Found, Value};
use protocol::parse_document_uri;

use crate::decode::{Decoder, Step, find, finite};
use crate::fault::Fault;
use crate::gofmt::{self, Verb};
use crate::schema::{Shape, fields, kinds};
use crate::tree::Slot;

/// Reads the next value into the `any` at `at`. Go makes a `float64` of
/// every number in it, and refuses one that is too large.
pub fn any(decoder: &mut Decoder<'_>, at: usize, depth: usize) -> Result<(), Fault> {
    decoder.cursor.peek_after_space();
    let start = decoder.cursor.pos;
    floats(decoder, depth)?;
    let text = decoder.cursor.input.get(start..decoder.cursor.pos);
    let slot = match text.unwrap_or_default() {
        b"null" => Slot::Zero,
        text => Slot::Raw(text),
    };
    decoder.set(at, slot);
    Ok(())
}

/// Reads the next value, inside `depth` open containers, as Go reads a
/// value into an `any`: every number must fit a `float64`.
fn floats(decoder: &mut Decoder<'_>, depth: usize) -> Result<(), Fault> {
    match decoder.found()? {
        Found::Number => {
            let literal = decoder.cursor.number()?;
            // Only an exponent or hundreds of digits can be too much.
            let small = literal.len() < 300 && !literal.contains(['e', 'E']);
            if !small && finite(literal).is_none() {
                decoder.refuse(Fault::number(literal, "float64"));
            }
        }
        Found::Array => {
            let mut more = !decoder.cursor.open(depth, b']')?;
            let mut index = 0;
            while more {
                decoder.inside(Step::Index(index), |decoder| floats(decoder, depth + 1))?;
                index += 1;
                more = !decoder.cursor.separator(b']', Context::AfterElement)?;
            }
        }
        Found::Object => {
            let mut more = !decoder.cursor.open(depth, b'}')?;
            while more {
                let name = decoder.cursor.key()?;
                decoder.inside(Step::Name(&name), |decoder| floats(decoder, depth + 1))?;
                more = !decoder.cursor.separator(b'}', Context::AfterPair)?;
            }
        }
        Found::Null | Found::Bool | Found::String => decoder.skip(depth)?,
    }
    Ok(())
}

/// The document URI that the string `text` names, as gopls's
/// `DocumentURI.UnmarshalText` reads it.
pub fn uri(text: Cow<'_, str>) -> Result<Cow<'_, str>, Fault> {
    let parsed = parse_document_uri(&text).map_err(|error| Fault::Said(error.to_string().into()));
    match parsed? {
        Cow::Owned(changed) => Ok(Cow::Owned(changed)),
        Cow::Borrowed(_) => Ok(text),
    }
}

/// The time that the string `text` spells, as Go's
/// `time.Time.UnmarshalJSON` reads it: the text is kept.
pub fn time(text: Cow<'_, str>) -> Result<Cow<'_, str>, Fault> {
    crate::time::check(text.as_bytes()).map_err(|said| Fault::Said(said.into()))?;
    Ok(text)
}

/// Reads the next value into the union at `at`, whose alternatives are
/// at the places `places`: `null` empties it, and else it holds the
/// first alternative that the value decodes into without an error.
pub fn union(
    decoder: &mut Decoder<'_>,
    places: &'static [u16],
    at: usize,
    depth: usize,
) -> Result<(), Fault> {
    let text = json::raw(&mut decoder.cursor, depth)?;
    if text == b"null" {
        decoder.set(at, Slot::Zero);
        return Ok(());
    }
    let found = text.first().copied().and_then(Found::starting);
    let fitting = kinds(places)
        .enumerate()
        .filter(|(_, kind)| found.is_none_or(|found| takes(kind.shape(), found)));
    for (alt, kind) in fitting {
        let mark = decoder.mark();
        let value = decoder.fresh();
        if decoder.nested(kind, text, value)?.is_none() {
            decoder.set(at, Slot::Choice { alt, at: value });
            return Ok(());
        }
        decoder.rewind(mark);
    }
    // gopls names the alternatives as its source spells them.
    let names: Vec<String> = kinds(places)
        .map(|kind| kind.get().name.replace("protocol.", ""))
        .collect();
    let tried = names.join(" ");
    decoder.refuse(Fault::Said(
        format!("unmarshal failed to match one of [{tried}]").into(),
    ));
    Ok(())
}

/// Whether a value of the kind `found`, which is not `null`, can be
/// read into a type of the shape `shape`. When it cannot, decoding it
/// is an error whatever is in the value, so a union need not try.
///
/// The alternatives of gopls's unions are structs, strings, a `bool`
/// and an `InsertReplaceEdit`. A shape that none of them has is tried.
fn takes(shape: Shape, found: Found) -> bool {
    match shape {
        Shape::Bool => found == Found::Bool,
        Shape::Text => found == Found::String,
        Shape::Struct(_) => found == Found::Object,
        Shape::Int32
        | Shape::Uint32
        | Shape::Float64
        | Shape::Any
        | Shape::Raw
        | Shape::Uri
        | Shape::Time
        | Shape::Pointer(_)
        | Shape::Slice(_)
        | Shape::Map(..)
        | Shape::Union(_)
        | Shape::Change(_)
        | Shape::Replace(_) => true,
    }
}

/// Reads the next value into the `DocumentChange` at `at`, as its
/// `UnmarshalJSON` does: the object is an edit when it has a
/// `textDocument`, and else its `kind` says what it is. The field for
/// that gets a new value, and the other three stay.
pub fn change(
    decoder: &mut Decoder<'_>,
    places: &'static [u16],
    at: usize,
    depth: usize,
) -> Result<(), Fault> {
    let text = json::raw(&mut decoder.cursor, depth)?;
    // The method first reads the value into a map of `any`.
    let map = decoder.apart(|decoder| {
        let outer = mem::replace(&mut decoder.cursor, Cursor::new(text));
        let read = match decoder.found()? {
            Found::Object | Found::Null => floats(decoder, 0),
            found @ (Found::Bool | Found::Number | Found::String | Found::Array) => {
                decoder.refuse(Fault::mismatch(found, "map[string]interface {}"));
                Ok(())
            }
        };
        decoder.cursor = outer;
        read
    })?;
    let which = match map.map_or_else(|| chosen(text), |fault| Err(fault.told(""))) {
        Ok(which) => which,
        Err(fault) => {
            decoder.refuse(fault);
            return Ok(());
        }
    };
    let first = decoder.record(places.len(), at);
    let Some(Shape::Pointer(to)) = fields(places).nth(which).map(|field| field.kind.shape()) else {
        return Ok(());
    };
    decoder.set(first + which, Slot::Zero);
    if let Some(fault) = decoder.nested(to, text, first + which)? {
        decoder.refuse(fault.told(to.get().short()));
    }
    Ok(())
}

/// Which field of a `DocumentChange` the object `text` is read into.
fn chosen(text: &[u8]) -> Result<usize, Fault> {
    let mut edit = false;
    let mut kind = None;
    json::members(text, |name, value| match &*name {
        "textDocument" => edit = true,
        "kind" => kind = Some(value),
        _ => {}
    })?;
    if edit {
        return Ok(0);
    }
    let kind = kind.and_then(|kind| json::parse(kind).ok());
    match kind.as_ref().and_then(Value::as_str) {
        Some("create") => Ok(1),
        Some("rename") => Ok(2),
        Some("delete") => Ok(3),
        _ => {
            let shown = gofmt::format(Verb::Quoted, kind.as_ref());
            Err(Fault::Said(
                format!("DocumentChanges: unexpected kind: {shown}").into(),
            ))
        }
    }
}

/// Reads the next value into the `InsertReplaceEdit` at `at`, as its
/// `UnmarshalJSON` does. It reads the object into a struct whose two
/// ranges are pointers, refuses it when both are nil, and dereferences
/// both otherwise: with one range gopls dies.
///
/// The only place of such an edit is a union, which handles `null`
/// itself and tries its next alternative after any error. So of an
/// error here nothing is seen but that there is one, and a value that
/// is no object is one without ranges.
pub fn replace(
    decoder: &mut Decoder<'_>,
    places: &'static [u16],
    at: usize,
    depth: usize,
) -> Result<(), Fault> {
    let found = decoder.found()?;
    let first = decoder.record(places.len(), at);
    let read = decoder.apart(|decoder| {
        if found == Found::Object {
            ranges(decoder, places, first, depth)
        } else {
            decoder.skip(depth)
        }
    })?;
    if let Some(fault) = read {
        decoder.refuse(fault);
        return Ok(());
    }
    let range = |index| !matches!(decoder.tree.slot(first + index), Slot::Zero);
    match (range(1), range(2)) {
        (true, true) => {}
        (false, false) => decoder.refuse(Fault::Said("not InsertReplaceEdit".into())),
        _ => return Err(Fault::Panic),
    }
    Ok(())
}

/// Reads the members of an `InsertReplaceEdit`. Its fields are the
/// text, then the two ranges, for which `null` means none.
fn ranges(
    decoder: &mut Decoder<'_>,
    places: &'static [u16],
    first: usize,
    depth: usize,
) -> Result<(), Fault> {
    let mut more = !decoder.cursor.open(depth, b'}')?;
    while more {
        let name = decoder.cursor.key()?;
        let field = find(places, &name);
        let none = decoder.found()? == Found::Null;
        match field {
            Some((index, _)) if index > 0 && none => {
                decoder.skip(depth + 1)?;
                decoder.set(first + index, Slot::Zero);
            }
            Some((index, field)) => decoder.inside(Step::Name(&name), |decoder| {
                decoder.value(field.kind, first + index, depth + 1)
            })?,
            None => decoder.skip(depth + 1)?,
        }
        more = !decoder.cursor.separator(b'}', Context::AfterPair)?;
    }
    Ok(())
}
