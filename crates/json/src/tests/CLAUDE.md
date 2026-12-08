# crates/json/src/tests

- `mod.rs` exercises parsing and writing together, with inputs taken
  from Go's `encoding/json` tests, and compares with a fixture file from
  the Go program in the crate's `tools/gofixtures` when
  `JSON_GO_FIXTURES` names one.
- `scan.rs` tests what the scanner offers a decoder of its own: `raw`,
  the text of one value, and `is_field`, Go's rule for which field takes
  a member. `members` is tested where it is used, in `crates/jsonrpc`.
