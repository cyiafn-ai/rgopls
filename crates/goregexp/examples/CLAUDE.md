# crates/goregexp/examples

- `bench.rs` times the engine on searches of the kinds gopls makes: one line
  of source, a file of 16 KiB, Go's own benchmark patterns on 1 MiB, and
  matches too long for the backtracker. `../tools/gobench/main.go` is the
  same program for Go's `regexp`. `../CLAUDE.md` says how to run and compare
  them.

A case added here is added to the Go program too, with the same name, so
that the two outputs join line by line. Each case prints the work it did,
because a matcher that finds nothing is fast.
