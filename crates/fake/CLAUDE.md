# crates/fake

What gopls's tests run a language server in: a port of
`gopls/internal/test/integration/fake`. It is the sandbox and the test
editor, a client that drives a server over `crates/jsonrpc`. The marker
runner uses both, and the integration tests will.

- `Cargo.toml` inherits everything from the workspace. The editor needs
  `json`, `jsonrpc`, `protocol`, `gosyntax` and `gounicode`; `recorded`
  and `txtar` are for the tests.
- `src/` holds the code.
- `tools/gofixtures/sandbox_dump_test.go` records what upstream's
  `fake.NewSandbox` writes for the small archives it lists, and the
  `go.sum` that `go list -mod=mod` then writes from the proxy.
- `tools/gofixtures/editor_dump_test.go` connects upstream's `fake.Editor`
  to a server that writes down every message, opens files, and has the
  server ask the editor each question a server may ask.

## Checking against upstream

After changing the sandbox or the editor, or the cases in a Go file:

```sh
crates/marker/tools/gofixtures/dump.sh crates/fake/tools/gofixtures \
    internal/test/integration/fake crates/fake/src/testdata
cargo test -p fake
```

`../marker/CLAUDE.md` says what the script does. The files it writes are
committed. The test runs the installed `go` command against the proxy the
sandbox wrote, which the owner approved for the gate: it needs no network,
because the proxy is a directory.

To drive a real server with the editor, name it in `RGOPLS_SERVER`, with
the `go` it should use first in `PATH`:

```sh
RGOPLS_SERVER=/path/to/gopls cargo test -p fake real_server
```

## Differences from upstream, on purpose

- A module zip stores its files as they are. Upstream deflates them. `go`
  reads both, and the `go.sum` it writes is the same, because the hash is
  of names and contents.
- The versions in a `list` file are in the order of the test archive.
  Upstream writes them in the order of a Go map.
- Upstream's sandbox can also sit in `GOPATH`, take a module cache, or use
  an outside proxy. The marker tests use none of that, so it is not here.
- The editor runs on the thread that calls it. Upstream's answers the
  server from other goroutines at any time; this one takes a message in
  only while it waits for an answer or in `wait_until`. A server cannot
  tell, because it has to wait for answers anyway.
- The editor keeps the document changes of a `workspace/applyEdit` for the
  test and does not make them. Upstream's makes them unless a test sets
  its own handler, and the marker runner always does.
- The capabilities of a test are laid over the editor's own by rules that
  give what Go's `json.Unmarshal` into upstream's struct gives for every
  `capabilities.json` in the vendored tests: see `src/CLAUDE.md`. A member
  that upstream's struct does not know stays, where Go drops it.
- Only what the marker tests need is here: no edits of buffers, no file
  watching, no saving or closing of files yet. The integration tests will
  add them.
