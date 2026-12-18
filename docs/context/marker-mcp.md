---
name: MCP in the marker tests
description: Read before working on the 12 MCP marker tests, the MCP client crate or rgopls's MCP server
---

Learned 2026-12-08 by the marker runner thread, from gopls v0.24.0 and its Go SDK (`github.com/modelcontextprotocol/go-sdk` v1.8.0, sources in `$(go env GOMODCACHE)/github.com/modelcontextprotocol/go-sdk@v1.8.0/mcp`).

What the binary does:
- `gopls -mcp.listen=localhost:0` (root flag, also a flag of `serve`) starts an HTTP server next to the LSP session on stdio and writes to stderr `mcp.go:71: Gopls MCP server: listening on 127.0.0.1:PORT`. An address that starts with `:` is refused.
- Transport is the old HTTP plus SSE one, at `/`. `GET /` answers `200`, headers `Cache-Control: no-cache`, `Connection: keep-alive`, `Content-Type: text/event-stream`, chunked, first event `event: endpoint` with `data: /?sessionid=<26 letters>`. The client posts each JSON-RPC message to that path with `Content-Type: application/json` (anything else is 415) and gets `202 Accepted` with `Content-Length: 0`. Answers come on the GET as `event: message\ndata: <json>\n\n`, one chunk an event. The `Host` header must be a loopback name or the answer is 403.
- The tools offered depend on the LSP setting `mcpTools`, read when the GET arrives, so the LSP session must be initialized first. An unknown tool is JSON-RPC error -32602 `unknown tool "x"`.

What upstream's test client (Go SDK) sends, recorded: `server/discover` (id 1, params `_meta` with protocol version 2026-07-28, client info `test` `v1.0.0`, capabilities `roots.listChanged`), then, because gopls answers with supported versions up to 2025-11-25, `initialize` (id 2, protocolVersion 2025-11-25), `notifications/initialized` with `params {}`, then `tools/call` with `{name, arguments}`. It connects after the initial workspace load and before any file is opened. Nothing is posted at the end.

`mcptool(tool, rawArgs, location=, output=)`: see `mcpToolMarker` in `marker_test.go`. `$WORKDIR` in string arguments (and strings in lists) becomes the working directory; `location` is added as an LSP Location; text contents are joined, a newline added, the working directory replaced by `$WORKDIR`, compared with the `output` golden.

Recorder: `transcript_dump_test.go` has a tap on the MCP handler: transcript lines start with `mcp>` (client) and `mcp<` (server) besides `>` and `<`.

Built (PR 39 merged, PR 41 opened 2026-12-08):
- `crates/mcp`, std only: `Client { name, version, timeout }.connect(address)` gives a `Session` with `begin_tool`, `poll_tool(&pending, wait)` and `call_tool`; `Content::{Text, Other(go type)}`; `Stub` (a scripted server, endpoint `/?sessionid=stub`, `posted(wait)`, `send`, `hang_up`); `watch(stderr)` gives a receiver of the addresses a server logs after `MCP server: listening on `. Equal to the Go SDK's client on 28 recorded sessions (`crates/mcp/tools/gofixtures/client_dump_test.go`).
- Runner: `marker::run`'s connect callback is `FnOnce(&Sandbox, &Config, bool) -> Result<Server, EditorError>` with `Server { editor, mcp: Option<String> }`; `suite::launch` appends `-mcp.listen=localhost:0`, pipes stderr and waits for the address (`timed out waiting for the address the server answers MCP on`). `tools.rs` has `mcptool`; `fake::Editor::attend` answers the LSP server while a tool runs. `Outcome::Unsupported` is gone.
- Replay transcripts may hold a test-only line `answered <id json>`: the server goes on once the editor answered that call.
- Go facts confirmed by recording: bad arguments report `fail to unmarshal arguments to map[string]any: ` plus Go's json error (`unexpected end of JSON input`, `json: cannot unmarshal array into Go value of type map[string]interface {}`); a missing or unnamed `output` is compared as empty, never "missing golden file".

rgopls today ends with `rgopls: the flag -mcp.listen is not built yet`. To pass the 12 tests it needs the flag, the stderr line, the SSE transport above, `server/discover` and `initialize` answers like gopls's, and the tools.
