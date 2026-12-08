# crates/gosyntax

The Go front end of the language server. It will hold tokens, scanner, syntax
tree, parser and printer. Today it holds the first layer: tokens, the scanner,
and the decoding and quoting of literals.

- `Cargo.toml` inherits everything from the workspace. `gounicode` supplies
  Go's character classes and UTF-8 decoding. `txtar` is for tests only: the
  corpus test reads the vendored marker archives.
- `src/` holds the code.

Every keystroke goes through this crate, so it follows two rules. A token is a
kind and a byte range, never a copy of text. Valid source allocates nothing
per token.

Each module is a port of a Go package, and its tests are that package's tests.
A deliberate difference from Go is written down in the `CLAUDE.md` of the
module that has it.
