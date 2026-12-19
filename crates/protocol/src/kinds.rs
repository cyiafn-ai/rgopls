//! The names of the kinds of symbols, as gopls's `protocol.SymbolKind`
//! writes them with Go's `%v`.

use std::borrow::Cow;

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

/// The name of the kind of symbol `number`, or `SymbolKind(N)` for a
/// number that names none.
#[must_use]
pub fn symbol_kind(number: i64) -> Cow<'static, str> {
    let name = usize::try_from(number - 1)
        .ok()
        .and_then(|at| KINDS.get(at));
    name.map_or_else(
        || Cow::Owned(format!("SymbolKind({number})")),
        |name| Cow::Borrowed(*name),
    )
}
