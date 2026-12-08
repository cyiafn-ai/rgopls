# crates/marker

The marker tests of gopls, and the runner that proves rgopls with them. The
408 tests are in `third_party/gopls/marker/testdata`. This crate is a port
of `gopls/internal/test/marker/marker_test.go`, one part at a time. It
loads a test and runs it against a server over the test editor of
`crates/fake`. It has all 40 of upstream's markers and runs every test.
For a test with the flag `-mcp` it also connects the client of
`crates/mcp` to the tools the server offers over the Model Context
Protocol.

- `Cargo.toml` inherits everything from the workspace. `txtar` reads the
  archive, `expect` the notes, `json` the settings, and `gounicode` splits
  words as Go does. `fake` has the sandbox and the editor, `protocol` the
  positions, `goregexp` the expressions of the notes, and `gosyntax`
  quotes text as Go does for the reports and reads the `true` and `false`
  of a flag. `mcp` is the client for the tools of a test with `-mcp`, and
  the server its tests stand in for those tools with. `jsonrpc` and
  `recorded` are for the tests.
- `src/` holds the code.
- `examples/` has the command that runs tests against a server.
  `RGOPLS_ONLY` picks tests by name and `RGOPLS_TIMEOUT` sets how many
  seconds a test waits for the server.
- `ported.txt` lists the tests that gopls v0.24.0 passes under this
  runner. A test counts as ported once it is there. The list of the
  tests that rgopls passes is `passing.txt` in `crates/rgopls`, and a
  test there holds rgopls to it with `run_named` and `against_list`.
- `tools/gofixtures/` records what upstream itself does. `dump.sh` copies
  gopls v0.24.0 out of the module cache, puts the `_test.go` files of a
  directory of this repository into a package of that copy and runs them
  there, which is the only place the unexported functions of the package
  can be called from. `crates/fake` uses the script too.
  `load_dump_test.go` writes what `loadMarkerTest` makes of every vendored
  test and of small archives. `transcript_dump_test.go` runs tests as
  upstream's `Test` does and writes down every message between the editor
  and the server, every message between the MCP client and the tools, and
  how each test ends.

## Checking against upstream

After changing the loader, or the cases in `load_dump_test.go`:

```sh
crates/marker/tools/gofixtures/dump.sh crates/marker/tools/gofixtures \
    internal/test/marker crates/marker/src/testdata
cargo test -p marker
```

The first run takes a minute to build gopls's test dependencies. The two
files it writes are committed, so the gate compares without Go.

After changing the runner or a marker, three checks, from the cheapest:

1. The gate replays `src/testdata/cases`: `src/CLAUDE.md` says what is
   there. After changing an archive or `variants.jsonl` there, record
   upstream again, with `RGOPLS_CASES_DIR` set to the absolute path of
   that directory before the `dump.sh` command above. The messages of a
   run differ each time in tokens, times and order, so the `.jsonl` files
   beside the archives change whenever they are recorded.
2. Replay every vendored test. Record upstream once, which takes half a
   minute and 15 MB, with `RGOPLS_TRANSCRIPT_DIR=/tmp/transcripts` before
   the `dump.sh` command, then run
   `RGOPLS_TRANSCRIPTS=/tmp/transcripts cargo test -p marker every_recorded`.
   Each test has to pass, and the editor and the MCP client have to send
   what upstream's sent, message for message.
3. Run against the reference gopls, with go1.27.0 first in `PATH`:
   `RGOPLS_SERVER=/path/to/gopls cargo test -p marker a_real_server`. It
   has to pass the tests of `ported.txt` and no other: the 402 that
   upstream runs with go1.27. The other 6 are skipped there too.

## Differences from upstream, on purpose

- Upstream keeps files in Go maps. Here they stay in the order of the
  archive, so a run is the same every time.
- `---x` and `-=x` are refused as flags that do not exist, where Go's
  `flag` package calls them bad syntax. Either way the test does not load.
- Upstream prints a warning for a file with a line that starts with `-- `.
  It is not an error there, and nothing is printed here.
- Upstream compares `-min_go` and `-max_go` with the Go that built the
  test binary. Here that is always go1.27, the release the expected
  output is for, whatever built the runner.
- A report starts with the same line as upstream's. Where upstream goes on
  with a diff of two lists or two texts, this runner prints both in full.
- Each test gets a server process of its own. Upstream runs all tests in
  one process against one shared cache.
- Upstream serves the MCP tools of a test from a handler inside the test
  process. Here the server of a test with `-mcp` is started with
  `-mcp.listen=localhost:0`, the flag that makes gopls serve them, and
  the runner reads the address from the line gopls logs to its standard
  error. A server that never logs one fails the test when the time of
  the editor runs out.
