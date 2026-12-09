# crates/gopath/src

- `lib.rs` is the whole crate: `clean`, `cleaned`, which borrows a
  path that is clean already, `join` and `is_abs`, with the tables of
  Go's `path_test.go` as tests.

`clean` works on elements, not on bytes as Go's does. The answers are the
same: an element is kept, dropped (`.` and the empty one) or takes the
element before it away (`..`), and a `..` with nothing before it stays
unless the path is rooted.
