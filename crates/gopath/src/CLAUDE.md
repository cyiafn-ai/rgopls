# crates/gopath/src

- `lib.rs` is the whole crate: `clean`, `cleaned`, which borrows a
  path that is clean already, `join`, `is_abs` and `rel`, with the
  tables of Go's `path_test.go` as tests. `rel` is Go 1.27's: it
  cleans its answer, so the way to where one started is `..` and not
  `../.`. It agreed with Go on 20,000 random pairs of paths.

`clean` works on elements, not on bytes as Go's does. The answers are the
same: an element is kept, dropped (`.` and the empty one) or takes the
element before it away (`..`), and a `..` with nothing before it stays
unless the path is rooted.
