# crates/gosyntax/src/scanner

A port of `go/scanner`. It returns the tokens and the messages that
`go/scanner` returns, in the same order.

- `mod.rs` holds the public types (`Scanner`, `Lexeme`, `Mode`, `Error`,
  `Parts`) and the token dispatch: white space, semicolon insertion,
  identifiers, operators and illegal characters.
- `cursor.rs` is the character reader: one character of lookahead, the
  line-start table and the error list. It is upstream's `next`, `peek` and
  `error`.
- `classes.rs` is the 256-entry table of byte classes that the inner loops
  test.
- `number.rs` scans number literals.
- `quoted.rs` scans rune, string and raw string literals and validates their
  escapes.
- `comment.rs` scans comments, parses line directives, and holds
  `strip_carriage_returns` and `literal_text`, which give the text Go
  stores for a comment and for a literal.
- `lines.rs` converts an offset to a line and a column with the line-start
  table: `line_column` as written, and `adjusted` after line directives
  are applied, which is `go/token`'s `PositionFor(pos, true)`.
  `adjusted_error` is where Go reports an error, which differs for a byte
  it reads ahead of a `/*line*/` directive.
- `tests/` holds the port of upstream's `scanner_test.go` and the corpus test.

## Structure

The gate allows one `impl` block per type, so the scanner cannot spread its
methods over files. `Cursor` owns the state every routine needs, and the
routines for numbers, quoted literals and comments are free functions over a
`Cursor`.

`Cursor::next` reports a NUL byte, invalid UTF-8 and a misplaced byte order
mark when the character becomes the current one, as upstream does. Keep that
timing: a caller that reads `errors` between two tokens sees what upstream's
error handler has been told by then.

`Cursor::skip_while` is the fast path. It runs over ASCII bytes of a class
without decoding them. A class must never hold NUL, newline or a byte of 0x80
and above, because those need an error, line bookkeeping or decoding.

## Data

- A `Lexeme` is 12 bytes: two `u32` offsets and the token. The text is the
  source between the offsets.
- The line-start table is a `Vec<u32>` that grows by doubling, and
  `into_parts` returns its spare capacity. It is the only allocation for valid
  source: scanning the 18,264 tokens of `net/http/server.go` calls the
  allocator 13 times.
- Errors and directives are `Vec`s that stay empty, and unallocated, for
  source without them. Errors are in the order upstream reports them, which
  the parser relies on: without `AllErrors` it drops an error on the line of
  the error before it.

## Differences from go/scanner

- A lexeme spans the source as it is. Upstream removes carriage returns from
  the text of comments and raw strings. Call `strip_carriage_returns` for
  that text.
- An inserted semicolon is an empty lexeme at the newline or at the end.
  Upstream gives it the text `"\n"`.
- Line directives are recorded in `Parts::directives` and never applied. The
  file name is the bytes as written. Upstream cleans the name and joins it to
  the directory of the scanned file, which the scanner here does not know.
- A directive whose line or column is 2^63 or more is invalid. Upstream wraps
  such a number to a negative one and accepts it.
- Upstream's `ErrorList`, with `Sort` and `RemoveMultiples`, is not ported.
  It works on file, line and column after directives are applied, so it
  belongs to the layer that applies them. The parser sorts its own result.
- Upstream's `dontInsertSemis` mode, which exists for its own tests, is not
  ported.
- Source past 4 GiB is not scanned, so that every offset fits in `u32`.
- A message that quotes source bytes that are not UTF-8 shows U+FFFD for
  each such byte. Upstream's message holds the bytes, and Go's JSON encoder
  replaces them in the same way when gopls sends the message.
