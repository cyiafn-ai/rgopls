# crates/fake

What gopls's tests run a language server in: a port of
`gopls/internal/test/integration/fake`. So far it is the sandbox. The test
editor, a client that drives a server over `crates/jsonrpc`, comes next.
The marker runner uses it, and the integration tests will.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies. `recorded`, `txtar` and `gosyntax` are for the tests.
- `src/` holds the code.
- `tools/gofixtures/sandbox_dump_test.go` records what upstream's
  `fake.NewSandbox` writes for the small archives it lists, and the
  `go.sum` that `go list -mod=mod` then writes from the proxy.

## Checking against upstream

After changing the sandbox, or the cases in the Go file:

```sh
crates/marker/tools/gofixtures/dump.sh crates/fake/tools/gofixtures \
    internal/test/integration/fake crates/fake/src/testdata
cargo test -p fake
```

`../marker/CLAUDE.md` says what the script does. The file it writes is
committed. The test runs the installed `go` command against the proxy the
sandbox wrote, which the owner approved for the gate: it needs no network,
because the proxy is a directory.

## Differences from upstream, on purpose

- A module zip stores its files as they are. Upstream deflates them. `go`
  reads both, and the `go.sum` it writes is the same, because the hash is
  of names and contents.
- The versions in a `list` file are in the order of the test archive.
  Upstream writes them in the order of a Go map.
- Upstream's sandbox can also sit in `GOPATH`, take a module cache, or use
  an outside proxy. The marker tests use none of that, so it is not here.
