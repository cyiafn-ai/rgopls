# crates/jsonrpc/examples

- `bench.rs` times `decode`, `Reader` and `Frame` on three messages of an
  editing session: a hover request, a change notification that carries a
  whole Go file, and a completion response with 500 items. It also times
  a `Conn` that answers a stream of hover requests, alone and with a
  `Queue` and a second thread behind it.
  `../tools/gobench/main.go` is the same program for Go's `jsonrpc2`.
  `../CLAUDE.md` says how to run and compare them.

A case added here is added to the Go program too, with the same name and
the same message, so that the two outputs join line by line. Each case
prints the work it did, and the two programs must print the same work.
