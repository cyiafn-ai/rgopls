# crates/gounicode

What Go's `unicode`, `unicode/utf8` and `strconv` packages know about
characters, for every crate that must agree with Go character for character:
which characters are letters, digits, upper case or printable, which are in
each general category and script, how a character folds to its case
variants, and how bytes that are not UTF-8 decode. It began as a module of `gosyntax` and moved out when `goregexp`
needed the same tables.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies.
- `src/` holds the code and the tables.
- `tools/genfold/main.go` is the Go program that prints `src/fold.rs`.
- `tools/gentables/main.go` is the Go program that writes `src/tables.bin`.

The tables are data generated from Go 1.27.0, which has Unicode 17.0.0, the
Go that gopls v0.24.0 is built with. They change only when that Go changes.
