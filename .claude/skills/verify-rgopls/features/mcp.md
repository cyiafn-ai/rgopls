# MCP server

`rgopls -mcp.listen=<host:port>` serves the tools of the editor's
session over the Model Context Protocol beside it, as gopls v0.24.0
does: HTTP with server-sent events, a session for each `GET`, each
message a `POST` to the path the first event names. Of the tools,
`go_workspace` and `go_search` are built; the others the session offers
fail with `rgopls: the MCP tool <name> is not built yet`.

## Sub-features

- The flag: `listening on <address>` on the standard error once it
  listens, `exiting` at the end; an address that starts with `:` ends
  the program with 2 and gopls's words.
- The transport: `202 Accepted` for a message, and Go's `http.Error`
  for a bad content type (415), a missing (400) or unknown (404)
  session, a body that is no message or is refused by the SDK's checks
  (400), another method (405) and another host than a loopback one
  (403).
- The protocol: `server/discover` for the protocol of 2026-07-28,
  `initialize`, `ping`, the lists of tools, prompts, resources and
  templates, `logging/setLevel`, and the SDK's errors for the rest and
  for calls before `initialize`.
- The tools a session offers, by the setting `mcpTools`, with gopls's
  descriptions and schemas; the arguments of a call checked against
  the schema with the words of `jsonschema-go`.
- `go_workspace`: what each view builds and from which modules.
  `go_search`: the workspace symbols of a query.

## How to get to it (user POV)

- An agent connected to `rgopls -mcp.listen=localhost:0` beside an
  editor.
- A contributor runs gopls's marker tests with `-mcp` and the
  comparison of `crates/rgopls/tests/mcp.rs`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), go1.27 first in `PATH`, and
the release build of [Folding ranges](./folding-ranges.md).

```sh
$C capture "$RUN" mcp-marker -- sh -c "RGOPLS_ONLY=mcptools/ cargo run --release -q -p marker --example run -- third_party/gopls/marker/testdata target/release/rgopls 2>&1 | grep -E '^(FAIL|[0-9]+ passed)'"
$C capture "$RUN" mcp-rgopls -- cargo test -q --release -p rgopls --test mcp
$C capture "$RUN" mcp-gopls -- sh -c "RGOPLS_MCP_SERVER=$HOME/ref/bin/gopls cargo test -q --release -p rgopls --test mcp mcp_answers"
$C capture "$RUN" mcp-refused -- target/release/rgopls -mcp.listen=:0
```

Expect:

- `mcp-marker`: ten `FAIL` lines, none of them `mcptools/search.txt`
  or `mcptools/workspace.txt`, and `2 passed, 10 failed, 0 skipped`.
- `mcp-rgopls`: `2 passed`: rgopls answers the five recorded scenarios
  as gopls did.
- `mcp-gopls`: `1 passed`: gopls itself still answers so, which shows
  the recording is gopls's.
- `mcp-refused`: exit code 2, and on the standard error `gopls:
  address :0 implicitly binds all network interfaces; please use an
  explicit host such as 0.0.0.0 (all interfaces) or localhost
  (safer)`.

## Gotchas

- Where gopls walks a Go map for an error (several extra properties,
  or two wrong properties of one object), its words change from run to
  run; the scenarios hold one such property at a time.
- gopls runs the calls of tools on goroutines, so a scenario waits
  150 ms after each post to keep the events in order.
- The marker tests with `-mcp` wait for the initial load before they
  call a tool; `go_workspace` does not wait for a load, in gopls either.
- Once, the first `mcp-marker` run in a fresh sandbox failed all twelve
  tests; the next eight runs gave `2 passed`. Run it again before
  reading a failure there as a fault.
