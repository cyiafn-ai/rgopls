# crates/mcp

The Model Context Protocol over HTTP with server-sent events: the server
that `rgopls -mcp.listen` runs, as the Go SDK's `SSEHandler` and
`Server` serve gopls's tools, and a client, as far as gopls's marker
tests use one. Twelve of those tests carry the `-mcp` flag: upstream's runner
then connects the client of the Go SDK
(`github.com/modelcontextprotocol/go-sdk` v1.8.0) to gopls's MCP server
and calls tools. This crate is that client, so that the Rust runner sends
a server what upstream's runner sends it, and reports a failure in the
same words. `crates/marker` uses it.

gopls serves MCP over HTTP with server-sent events, the transport of the
protocol of 2024: the client asks for a stream of events with a `GET`,
the first event names the path to post to, each message of the client is
a `POST` of its own, and the answers come as events. `gopls
-mcp.listen=localhost:0` serves it beside the editor's session and logs
`Gopls MCP server: listening on <address>` to its standard error.

- `Cargo.toml` inherits everything from the workspace. `jsonrpc` writes
  and decodes the messages, `json` reads results, and `gosyntax` quotes
  text as Go's `%q` does for the errors. `fake` and `recorded` are for
  the test that runs a real server.
- `src/` holds the code.
- `tools/gofixtures/client_dump_test.go` runs the SDK's client, set up
  as upstream's `newEnv` sets it up, against a server that answers from a
  script, and writes down what the client posts and how connecting and
  each call end.

## Checking against Go

After changing the client, or the scenarios in the Go file:

```sh
crates/marker/tools/gofixtures/dump.sh crates/mcp/tools/gofixtures \
    internal/mcp crates/mcp/src/testdata
cargo test -p mcp
```

The script is the one of `crates/marker`, whose `CLAUDE.md` says what it
does. The file it writes is committed, so the gate compares without Go.
The test plays each scenario with the stub of this crate in the place of
the Go server.

To run the client against a real server, name it in `RGOPLS_SERVER`, with
the `go` it should use first in `PATH`:

```sh
RGOPLS_SERVER=/path/to/gopls cargo test -p mcp a_real_server
```

## Differences from the SDK, on purpose

- The SDK's client first asks `server/discover` in the protocol of
  2026-07-28 and uses that protocol if the server offers it. No server
  speaks it over this transport, the SDK's own included, so this client
  only sends the question, as the SDK does, and then initializes in
  2025-11-25. A server that does offer 2026-07-28 is an error here.
- The SDK waits without a limit. A call here fails after the client's
  timeout with `no answer within N seconds`.
- The SDK keeps connections open between posts. Here each post has a
  connection of its own, which a server cannot tell from a client that
  does not reuse one.
- A result whose JSON is of the wrong kind, such as a number for `text`,
  is refused in this crate's words. The SDK's words are those of
  `encoding/json` for its private types.
- Only what the marker tests do is here: connecting and calling a tool.

## The server, and where it differs from the SDK

`crates/rgopls/tests/mcp.rs` compares the server, run by the `rgopls`
binary, with gopls's answers to 60 requests over HTTP: every method,
every refusal of a post, and the checks of arguments.

- A body has no limit of size; the SDK refuses one over 10 MB.
- A call of a tool with parameters that do not decode, such as a name
  that is a number, is answered as an unknown tool with no name; the
  SDK words Go's decoding error.
- The session id is drawn from the hasher of the standard library,
  where Go's `rand.Text` reads the system's random source.
