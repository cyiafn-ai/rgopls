# crates/lsptypes/examples

- `bench.rs` times `decode` on the parameters of five requests: a hover,
  a completion item that is resolved, a code action request with 20
  diagnostics, an `initialize` with every client capability set, and a
  change that carries a Go file of 1,500 functions. For each it also
  prints the bytes of heap that the decoded value holds. The Go program
  in the crate's `tools/gobench` is the same for Go's `encoding/json`
  with gopls's types. The crate's `CLAUDE.md` says how to run and
  compare them.
- `listed.json` is the package `net/http` as `go list -json` of
  Go 1.27 prints it with the fields gopls asks for. The case `listed`
  reads it 200 times, one after the other, as a stream.
- `initialize.json` is the parameters of that `initialize` request. The
  Go program writes it with `-initialize`, from gopls's own type, so it
  is never edited by hand.

A case added here is added to the Go program too, with the same name and
the same parameters, so that the two outputs join line by line. Each
case prints the bytes it decoded, and the two programs must print the
same number.
