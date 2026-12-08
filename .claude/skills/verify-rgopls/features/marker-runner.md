# Marker runner

A contributor runs the marker tests of gopls against a language server:
rgopls, to see what it passes, or a reference gopls, to check the runner.

## Sub-features

- Runs every test under a directory, each against a server process of its
  own, and prints one line a test: `pass`, `skip` with the reason, or
  `FAIL` with the reasons indented under it.
- Ends with a line of counts, and exits with 1 when a test failed and 0
  when none did.
- `RGOPLS_ONLY=<text>` runs only the tests whose name holds the text.
- Exits with 2 and says why on stderr when it cannot start: no server
  named, no `go` command, no such directory.
- Against gopls v0.24.0 with go1.27.0 it passes exactly the tests listed in
  `crates/marker/ported.txt`.
- Markers it runs: `loc`, `defloc`, `def`, `typedef`, `refs`,
  `implementation`, `diag`, `hover`, `hovererr`, `rename`, `renameerr`,
  `format`, `codeaction`, `quickfix`, `quickfixerr`, `item`, `complete`,
  `rank`, `snippet`, `acceptcompletion`, `hiloc`, `highlight`,
  `highlightall`, `token`, `signature`, `foldingrange`,
  `selectionrange`, `incomingcalls`, `outgoingcalls`, `subtypes`,
  `supertypes`, `preparerename`, `symbol`, `workspacesymbol`,
  `inlayhints`, `documentlink`, `codelenses`, `target`,
  `resolvetarget` and `mcptool`: all 40 of upstream's. A failed `rename`
  shows the diff the server's changes make.
- A test with the flag `-mcp` gets its server started with
  `-mcp.listen=localhost:0` after the other arguments. The runner reads
  the address the server logs to stderr, connects an MCP client once the
  workspace is loaded, and `mcptool` calls a tool and compares the text
  it answers with expected output.
- `codeaction`, `quickfix` and `quickfixerr` take the one code action of a
  kind, ask for its edit or run its command, answer the questions the
  command asks, and check the changes against diffs or whole files. A
  place with no such action lists the actions the server did offer.
- `complete` and `snippet` ask for the completions at a place and leave
  out keywords and Go's builtin names unless the flags of the test keep
  them. `rank` checks the order of some labels. `acceptcompletion` makes
  the edit of one item and checks the file. A failed `complete` lists the
  items wanted and the items the server gave.
- `highlight` and `highlightall` check the highlights of a place with
  their kinds, `token` the type and modifiers of the one semantic token
  of a place, and `signature` the one signature shown at a place and its
  active parameter. `foldingrange` and `selectionrange` write the ranges
  into text and compare it with expected output.
- `incomingcalls` and `outgoingcalls` check the functions on one side of
  the calls of a function, `subtypes` and `supertypes` the types around
  a type. `preparerename` checks what a rename at a place would rename.
  `symbol` and `workspacesymbol` list symbols, `inlayhints` writes the
  hints into the file and `documentlink` lists the links, each compared
  with expected output. `codelenses` checks the code lenses of a file
  against its `codelens` notes. `resolvetarget` checks what the command
  `gopls.resolve_target` resolves a name to.

## How to get to it (user POV)

- `cargo run -p marker --example run -- <directory of tests> <server>
  [arguments of the server]`, with the `go` the server should use first in
  `PATH`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, and a `go` command in `PATH`.
The last drive also needs the reference gopls and go1.27.0:

```sh
GOTOOLCHAIN=go1.27.0 GOBIN=$HOME/ref/bin go install golang.org/x/tools/gopls@v0.24.0
GO127=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)
```

```sh
T=third_party/gopls/marker/testdata
$C capture "$RUN" marker-runner-build-rgopls -- cargo build --quiet --locked -p rgopls
$C capture "$RUN" marker-runner-build -- cargo build --quiet --locked -p marker --example run
$C capture "$RUN" marker-runner-usage -- target/debug/examples/run $T
$C capture "$RUN" marker-runner-no-tests -- target/debug/examples/run no-such-directory target/debug/rgopls
$C capture "$RUN" marker-runner-only -- env RGOPLS_ONLY=hover/basiclit target/debug/examples/run $T target/debug/rgopls
$C capture "$RUN" marker-runner-mcp-rgopls -- env RGOPLS_ONLY=mcptools/workspace.txt target/debug/examples/run $T target/debug/rgopls
$C capture "$RUN" marker-runner-gopls -- env PATH="$GO127/bin:$PATH" target/debug/examples/run $T "$HOME/ref/bin/gopls"
```

- Expected for `build-rgopls` and `build`: exit code 0.
- Expected for `usage`: exit code 2, stdout empty, stderr is the usage line.
- Expected for `no-tests`: exit code 2, stdout empty, stderr names the
  missing directory.
- Expected for `only`, while rgopls loads no workspace: after two minutes
  exit code 1, one `FAIL` line for `hover/basiclit.txt` with the reason
  `timed out waiting for diagnosing initial workspace load`, and counts
  of 0 passed, 1 failed and 0 skipped.
- Expected for `mcp-rgopls`, while rgopls refuses `-mcp.listen`: at once
  exit code 1, one `FAIL` line for `mcptools/workspace.txt` with the
  reason `connecting: reading from the server: failed reading header
  line: EOF`, and counts of 0 passed, 1 failed and 0 skipped.
- Expected for `gopls`: exit code 0, no `FAIL` line, the `pass` lines
  name exactly the tests of `crates/marker/ported.txt`, 12 of them under
  `mcptools/`, and the counts are 402 passed, 0 failed and 6 skipped.

## Gotchas

- `cargo build --example run` builds the example alone, so the `rgopls`
  binary needs a build of its own.
- The counts of skipped and failed tests depend on the `go` in `PATH`: a
  few tests bound the version of the `go` command. With go1.27.0, 6 tests
  are skipped.
- The server gets the `PATH` of the runner. gopls v0.24.0 with an older
  `go` fails tests that need go1.27, so put go1.27.0 first. Seven failures
  that say `go.mod requires go >= 1.27` or `no package metadata` mean an
  older `go` came first.
- rgopls runs a session and loads no workspace yet, so every test waits
  out the runner's limit of two minutes for the first diagnostics. That
  is why no drive runs all 408 tests against rgopls. Bring that drive
  back, with the tests it passes, with the change that loads a workspace.
- rgopls does not serve MCP yet: it ends with `the flag -mcp.listen is
  not built yet`, which the runner reads as a server that hung up. The
  runner takes the server's stderr for itself in a test with `-mcp`, so
  that message is not shown. A server that takes the flag and logs no
  `MCP server: listening on` line with an address fails the test with
  `timed out waiting for the address the server answers MCP on`.
