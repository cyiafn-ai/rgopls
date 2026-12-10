# crates/gosyntax/src/ast/tests

- `mod.rs` holds the unit tests of the tree itself: the size of ids, lists
  and the commonest nodes, the round trip of an index through an id, the
  kind a tagged id reports, `Pos` arithmetic, what `Tree` answers for an id
  it does not hold, what a full tree does with one node more, the made-up
  name `_`, `unparen`, and the field names `visit` reports.
- `comment.rs` tests the text of a comment group and `is_directive` on
  Go's own tables.
- `directive.rs` tests `Directive` on the tables of Go's
  `directive_test.go`.
- `remap.rs` tests that `graft` moves the positions of the statement it
  copies and adds no import, and that `replace` swaps a child only where
  a node of its kind can be.
- `slots.rs` tests that every expression of a parsed file has a slot of
  its own and that a file without expressions has none.

These tests build small trees by hand. Whether the parser builds the right
tree is tested against Go, in the tests of the parser.
