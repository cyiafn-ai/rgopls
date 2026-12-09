//! A package that `go list` printed as Go's `%+v` shows it: what
//! go/packages puts into the error for a package without an import
//! path.

use std::fmt::Write as _;

use lsptypes::{Shape, Value};

use super::read::text;

/// What stands where Go prints the address of a module. The address
/// is another one in every run of gopls.
const ADDRESS: &str = "0xc000000000";

/// The type of the error of a package in a list of them, which has a
/// `String` method.
const LISTED: &str = "*packagesinternal.PackageError";

/// Writes `items` between `open` and `close`, with a space between
/// two of them.
fn spaced<T>(
    out: &mut String,
    (open, close): (&str, char),
    items: impl Iterator<Item = T>,
    write: impl Fn(&mut String, T),
) {
    out.push_str(open);
    for (index, item) in items.enumerate() {
        if index > 0 {
            out.push(' ');
        }
        write(out, item);
    }
    out.push(close);
}

/// Writes a name, a colon and the value under the name.
fn member(out: &mut String, (name, value): (&str, Value<'_, '_>)) {
    out.push_str(name);
    out.push(':');
    write(out, value);
}

/// Writes `value` as `%+v` does: a string bare, a list in brackets, a
/// map in the order of its keys, and of a pointer only that it is nil
/// or where it points, but for the error of a dependency.
fn write(out: &mut String, value: Value<'_, '_>) {
    match value.kind().shape() {
        Shape::Text => out.push_str(value.text()),
        Shape::Bool => out.push_str(if value.bool() { "true" } else { "false" }),
        Shape::Pointer(_) => match value.pointee() {
            None => out.push_str("<nil>"),
            // The error of a dependency writes itself.
            Some(error) if value.kind().get().name == LISTED => {
                let _written = write!(
                    out,
                    "{}: {} (import stack: ",
                    text(error, 1),
                    text(error, 2)
                );
                error.nth(0).into_iter().for_each(|stack| write(out, stack));
                out.push(')');
            }
            Some(_) => out.push_str(ADDRESS),
        },
        Shape::Slice(_) => spaced(out, ("[", ']'), value.items(), write),
        Shape::Map(..) => {
            let mut entries: Vec<_> = value.entries().collect();
            entries.sort_unstable_by_key(|&(key, _)| key);
            spaced(out, ("map[", ']'), entries.into_iter(), member);
        }
        Shape::Struct(_) => {
            let fields = value.fields().map(|(field, value)| (field.name, value));
            spaced(out, ("{", '}'), fields, member);
        }
        // No field of a listed package is of such a type.
        Shape::Int32
        | Shape::Uint32
        | Shape::Float64
        | Shape::Any
        | Shape::Raw
        | Shape::Uri
        | Shape::Time
        | Shape::Change(_)
        | Shape::Replace(_)
        | Shape::Union(_) => {}
    }
}

/// The pointer to the package `package` as `%+v` shows it.
pub fn pointer(package: Value<'_, '_>) -> String {
    let mut out = String::from("&");
    write(&mut out, package);
    out
}
