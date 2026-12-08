# crates/txtar/src

- `lib.rs` is the whole crate: `parse`, `format` and the `Archive` and `File`
  types. Parsing borrows from the input and copies only content that needs a
  final newline added.

The tests are upstream's `archive_test.go` cases, plus one that parses every
vendored marker test under `third_party/gopls/`.
