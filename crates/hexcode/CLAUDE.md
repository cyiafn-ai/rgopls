# crates/hexcode

Test support. The Go programs under `crates/*/tools/gofixtures` record
arbitrary bytes, and the ones that write them as hexadecimal text are read
back with this crate, so that each test file does not carry its own decoder.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies.
- `src/` holds the code.

Other fixture files write bytes as Go string literals and read them with
`gosyntax::literal::unquote_bytes`. Use hexadecimal where a field must hold
no space, tab or comma.
