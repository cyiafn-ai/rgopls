# crates/rgopls/tests

Tests that run the built `rgopls` binary, as upstream's integration tests
of `internal/cmd` run gopls.

- `help.rs` is gopls's `help_test.go`: `TestHelpFiles` and
  `TestVerboseHelp` compare `<command> -h` with the files of
  `third_party/gopls/cmd/usage/`, and `TestHelpTree` walks `gopls help`
  down the commands. It also checks what the binary says where gopls
  would run a command.
- `integration.rs` is gopls's `integration_test.go` for the commands
  that are built. So far that is `TestVersion`. In place of
  `TestProfileFlags` it checks that a profile flag is refused: see the
  differences in `crates/rgopls/src/version/`.
- `serve.rs` runs the binary as a server: a session from `initialize`
  to `exit`, the exit codes after `exit`, at the end of the input and
  for input that is no message, the path a handshake reports, and the
  command lines that start no server. The sessions themselves are
  compared with gopls in `crates/rgopls/src/serve/tests/`, without a process.

- `mcp.rs` runs the binary with `-mcp.listen` and plays five scenarios
  of requests over HTTP to it, comparing every answer and the stream of
  events with gopls's in `testdata/mcp.jsonl`, which the test records
  again from gopls with `RGOPLS_MCP_SERVER` and `RGOPLS_MCP_RECORD`.
  It also checks the refusal of an address without a host.

- `marker.rs` holds the binary to `crates/rgopls/passing.txt`, the marker
  tests of gopls that rgopls passes, with the runner of `crates/marker`.
  A listed test has to pass. The tests that are not listed run only
  with `RGOPLS_UNLISTED_TIMEOUT` set to a number of seconds, because
  many of them wait out their time limit: then one that passes has to
  be listed. `go` has to be go1.27, which the expected output is for:
  `cargo xtask check` puts that release first in `PATH`, and a bare
  `cargo test` needs it there too.

`bug.hlp` there has no command: gopls v0.24.0 has no `bug` command and
its own test never reads the file.
