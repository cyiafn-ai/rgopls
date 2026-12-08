# crates/gosyntax/src/literal

`strconv.Unquote`, `strconv.Quote` and `strconv.QuoteRune`, which read and
write the text of Go string and rune literals, and `strconv.ParseBool`.

- `mod.rs` re-exports the public functions.
- `decode.rs` is `Unquote`: `unquote`, `unquote_bytes` and `UnquoteError`,
  and `unquote_prefix`, which reads the literal a text starts with as
  `QuotedPrefix` followed by `Unquote` does.
  It also has `parse_bool`, the one reading of `true` and `false` that the
  flag parsers of `crates/marker` and `crates/rgopls` share.
- `encode.rs` is `Quote`: `quote`, `quote_bytes` and `quote_rune`, and
  `is_print`, Go's `unicode.IsPrint`, which decides what they escape.
- `tests.rs` holds the tables of upstream's `quote_test.go`: `quotetests`,
  `quoterunetests`, `unquotetests`, `misquoted` and the cases of
  `TestUnquoteInvalidUTF8`.

A Go string is bytes, not UTF-8: the literal `"\xff"` has a value of one byte.
The `_bytes` functions are the exact ports. `unquote` and `quote` are the same
code for callers that hold `str`, and `unquote` reports a value that is not
UTF-8 as `UnquoteError::NotUtf8`, an error Go does not have.

`unquote` borrows the text between the quotes when the literal has no escape,
and allocates only to decode.

Not ported, because nothing needs them yet: `QuoteToASCII`, `QuoteToGraphic`,
`QuoteRuneToASCII`, `QuoteRuneToGraphic`, `CanBackquote` and the `Append`
variants.
