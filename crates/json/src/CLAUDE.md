# crates/json/src

- `lib.rs` declares the modules and re-exports the public names.
- `value.rs` is the value tree: `Value`, `Number` and `Object`. An object is
  a vector of members in insertion order. Lookups scan from the end, which is
  faster than hashing for the small objects of LSP and makes the last
  duplicate key win, as in Go. A value is built from an array of pairs,
  and `sort_keys` puts the members of every object in order, which is how
  tests compare two messages whatever order their members came in.
- `cursor.rs` is `Cursor`, the reading position and the syntax the parser
  and the scanner share: white space, separators, keys, literals, numbers,
  and every error with its offset. It is public for a decoder that reads
  JSON into types of its own, which `crates/lsptypes` is.
- `parse.rs` is the parser. It keeps open containers on its own stack and
  never recurses. Strings borrow from the input unless they hold an escape.
- `scan.rs` is the scanner: `members` checks a text exactly as the parser
  does, builds nothing, and reports the members of a top-level object as
  the bytes they were written with. `crates/jsonrpc` reads messages with
  it, as Go does with `json.RawMessage`. Open containers are one bit each
  in a fixed array, so a scan allocates only for a key with an escape.
  `raw` is the same check for the one value at a `Cursor`, and gives its
  text. `depth` is how deep arrays and objects nest in a valid text,
  which `crates/jsonrpc` holds against Go's limit for what it writes. `is_field` is how Go's `encoding/json` matches a member to a
  field: by name, and else without regard to case.
- `string.rs` decodes string literals: a fast scan for the closing quote, and
  a copying decoder for literals with escapes. The scan tests eight bytes
  at a time. `skip` is the decoder with nowhere to copy to, so the scanner
  finds the same errors at the same offsets. Each byte that is not valid
  UTF-8 becomes one U+FFFD, as in Go.
- `write.rs` is the writer, compact and indented, with Go's string escaping
  and float formatting.
- `fault.rs` holds the syntax error with Go 1.27's wording and offsets.
- `tests/` holds the tests.

An integer literal that fits `i64` stays an integer, so ids and positions
never pass through a float. Everything else is an `f64`, as in Go.
