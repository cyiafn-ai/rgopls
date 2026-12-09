//! Whether two packages that `go list` printed under one import path
//! say the same: Go's `reflect.DeepEqual` of two `jsonPackage`s.

use lsptypes::{Shape, Value};

/// What tells two times apart to Go: the day, the hour, the minutes
/// and seconds, the billionths of a second, and the offset in seconds
/// if the time names one. `Z` names none.
type Moment<'a> = (&'a str, u32, &'a str, u32, Option<i32>);

/// The moment that `text` spells, which Go took for a time: the
/// layout of RFC 3339 as `time.Parse` reads it, with an hour of one
/// digit and a comma before the fraction.
fn moment(text: &str) -> Option<Moment<'_>> {
    let (day, clock) = text.split_once('T')?;
    let (hour, clock) = clock.split_once(':')?;
    let (minutes, mut rest) = clock.split_at_checked(5)?;
    let mut nanos = 0;
    if let Some(fraction) = rest.strip_prefix(['.', ',']) {
        let len = fraction.bytes().take_while(u8::is_ascii_digit).count();
        let (digits, zone) = fraction.split_at_checked(len)?;
        // Go keeps nine digits and reads `.5` as `.500000000`.
        let kept = format!("{digits:0<9.9}");
        nanos = kept.parse().ok()?;
        rest = zone;
    }
    let offset = if rest == "Z" {
        None
    } else {
        let (hours, minutes) = rest.get(1..)?.split_once(':')?;
        let seconds = (hours.parse::<i32>().ok()? * 60 + minutes.parse::<i32>().ok()?) * 60;
        Some(if rest.starts_with('-') {
            -seconds
        } else {
            seconds
        })
    };
    Some((day, hour.parse().ok()?, minutes, nanos, offset))
}

/// Whether Go takes the maps `a` and `b` for equal.
fn maps_alike(a: Value<'_, '_>, b: Value<'_, '_>) -> bool {
    a.is_nil() == b.is_nil()
        && a.entries().len() == b.entries().len()
        && a.entries().all(|(key, value)| {
            let mut others = b.entries();
            others.any(|(other, twin)| other == key && alike(value, twin))
        })
}

/// Whether `reflect.DeepEqual` takes `a` and `b`, two values of one
/// type that the `go` command prints, for equal: a nil slice is not
/// an empty one, and two times are equal when they are one instant
/// with one offset, however they are spelt.
pub fn alike(a: Value<'_, '_>, b: Value<'_, '_>) -> bool {
    match a.kind().shape() {
        Shape::Bool => a.bool() == b.bool(),
        Shape::Text | Shape::Uri => a.text() == b.text(),
        Shape::Time => moment(a.text()) == moment(b.text()),
        Shape::Pointer(_) => match (a.pointee(), b.pointee()) {
            (None, None) => true,
            (Some(a), Some(b)) => alike(a, b),
            (None, Some(_)) | (Some(_), None) => false,
        },
        Shape::Slice(_) => {
            a.is_nil() == b.is_nil()
                && a.items().len() == b.items().len()
                && a.items().zip(b.items()).all(|(a, b)| alike(a, b))
        }
        Shape::Map(..) => maps_alike(a, b),
        Shape::Struct(_) => {
            let mut pairs = a.fields().zip(b.fields());
            pairs.all(|((_, a), (_, b))| alike(a, b))
        }
        // Nothing the `go` command prints is read into such a type.
        Shape::Int32
        | Shape::Uint32
        | Shape::Float64
        | Shape::Any
        | Shape::Raw
        | Shape::Change(_)
        | Shape::Replace(_)
        | Shape::Union(_) => false,
    }
}
