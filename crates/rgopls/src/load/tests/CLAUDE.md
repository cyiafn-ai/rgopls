# crates/rgopls/src/load/tests

The tests of a load. They are for Unix.

- `mod.rs` runs loads against shell scripts that stand in for the `go`
  command, and reads made-up runs of `go list`.
- `native.rs` runs loads that `golist` answers, beside a made-up
  GOROOT whose `go` command refuses to list packages, with and without
  unsaved texts.
