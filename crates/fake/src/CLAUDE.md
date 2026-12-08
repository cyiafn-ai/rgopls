# crates/fake/src

- `lib.rs` declares the modules and exports their items.
- `sandbox.rs` is `Sandbox`: `work`, `proxy` and `gopath` under one
  directory, the Go environment that points at them, and `run_go`.
  `Entry` is a file to write and `Variable` a variable of an environment.
- `proxy.rs` writes the Go proxy: upstream's `WriteProxy` and
  `proxydir.WriteModuleVersion`.
- `zip.rs` is the zip writer for module zips, and `crc32`.
- `config.rs` is `Config`, the settings the editor gives the server and
  the capabilities it announces: upstream's `EditorConfig`, `makeSettings`
  and `clientCapabilities`. `resolves_edits` is upstream's
  `EditResolveSupport`.
- `editor.rs` is `Editor`: the handshake, open files, calls and
  notifications, the answers to what a server asks, and waiting.
- `state.rs` is `State`, what the server has told the editor: upstream's
  `integration.State`, as far as the marker tests ask about it.
- `fault.rs` is `EditorError`.
- `tests.rs` compares with what upstream's sandbox writes. Tests make
  their directories with `recorded::scratch`.
- `recorder.rs` is the server the editor's tests run against, and
  `replay.rs` holds those tests: the comparison with what upstream's
  editor sends, the state, waiting, and a run against a real server.
- `testdata/sandbox.tsv` and `testdata/editor.tsv` hold upstream's
  answers.

## What the code alone does not show

- `$SANDBOX_WORKDIR` in a file of the working directory becomes the path
  of that directory. Proxy files are written as they are.
- The Go environment sets `GO111MODULE` and `GOMODCACHE` to the empty
  string on purpose: that takes a setting of the machine away, so the
  module cache is `gopath/pkg/mod`.
- `GOTOOLCHAIN=local` keeps a test from downloading a toolchain. The `go`
  that runs is the first on `PATH`.
- The module cache that `go` fills is read-only, so `Sandbox::remove`
  asks `go clean -modcache` to delete it first, as upstream does, and only
  when there is one.
- A proxy file named without an `@` is a module with an empty version.
  Upstream has the same odd answer, and no test relies on it.
- The editor makes one call at a time and counts its ids from 1. While it
  waits for the answer it answers what the server asks and takes the
  notifications in, so `State` is as new as the last wait. `jsonrpc::Conn`
  pairs answers with calls for a caller on several threads; the editor has
  one thread and keeps its own loop. `Editor::attend` is for a caller
  that waits for something else than the server, such as the answer of
  an MCP tool: it takes in what has come and does not wait.
- After `exit`, `Editor::close` takes any end of the stream as the server
  having gone, not only a clean one: gopls can exit in the middle of a
  message. The test server hangs up that way.
- Capabilities are laid over the defaults like this: an object is merged
  member by member; an array, a string, a number or `true` replaces what
  was there; `false` and `null` take the member away, because Go leaves
  such a field out when it writes the struct. `textDocument.foldingRange`
  gets `"rangeLimit": 0`, the one field Go writes even when it is zero that
  a vendored test reaches. `"formats": null` in the defaults is what Go
  writes for upstream's nil slice.
- Verbose progress is on in the settings because tests wait for the titles
  of the server's work: "diagnosing initial workspace load" ends once
  after the handshake, and "diagnosing opened files" once for each file
  that was opened.
- A server the editor started is killed when the editor is dropped, so a
  test that fails leaves no process behind.
- A step of the test server's script that starts with `tell ` is a
  notification; any other is a call whose answer is written down.
