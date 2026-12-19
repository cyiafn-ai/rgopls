# rgopls MCP server mode

`-mcp.listen` serves the editor's session's tools over MCP (gopls's
`internal/mcp`, Go SDK `github.com/modelcontextprotocol/go-sdk` v1.8.0,
`github.com/google/jsonschema-go` v0.4.3). Slice 1 (2026-12-19): the
transport, the protocol, the tool table, `go_workspace`, `go_search`.
Marker: `mcptools/workspace.txt` and `search.txt` pass; the other ten
need the other tools.

## Where it lives

- `crates/mcp`: `serve.rs` (HTTP/SSE server), `session.rs` (protocol),
  `methods.rs` (the SDK's `checkRequest`, `validateRequestMeta`),
  `schema.rs` (argument checks).
- `crates/rgopls/src/serve/mcp/`: the host (`Gopls`), tools as errands
  in the editor's queue (`rgopls/errand` notifications with a ticket),
  `tools.rs` (table from gopls's `tools/list`), one file per tool.
- `wsymbol::matched` is the structured workspace-symbol search both
  `workspace/symbol` and `go_search` use.

## gopls and SDK facts

- Logs on stderr, no date: `mcp.go:71: Gopls MCP server: listening on
  127.0.0.1:PORT`, at the end `mcp.go:87: Gopls MCP server: exiting`.
  `:0` exits 2 with "implicitly binds all network interfaces".
- `serve -mcp.listen` has no roots handler: gopls never asks
  `roots/list`.
- The SSE `GET` writes headers sorted (Cache-Control, Connection,
  Content-Type), then Date, Transfer-Encoding; first event `endpoint`
  with `/?sessionid=<26 base32>`; the session must be registered before
  that event (a client posts at once: we hit a 404 race).
- `http.Error`: `Content-Type: text/plain; charset=utf-8`,
  `X-Content-Type-Options: nosniff`, Date, Content-Length, body + `\n`.
  Order of checks: loopback Host (403), POST content type (415),
  sessionid (400 / 404), then other methods (405, `Allow: GET, POST`),
  body decode (400 `failed to parse body`), `checkRequest` (400 `JSON
  RPC not handled: "m" unsupported`, `invalid request: missing id for
  "m"`, `unexpected id`, `missing required "params"`).
- Before `initialize` a call other than initialize, ping, setLevel,
  subscribe, unsubscribe, discover is code 0 `method "m" is invalid
  during session initialization`. `server/discover` needs `_meta` with
  protocolVersion >= 2026-07-28 and clientCapabilities, else -32601
  `method not found: "server/discover"` or -32602 `missing or invalid
  _meta field ...`.
- Tool results: text content; failures `isError: true`. Argument
  errors are results: `validating "arguments": validating root: ...`
  with `%v` of the decoded value (maps sorted, floats `%v`,
  `<invalid reflect.Value>` for null), Go's json error with the raw
  text for a non-object. Extra properties and property order follow a
  Go map: nondeterministic with two or more.
- tools/list is sorted by name; members description, inputSchema,
  name, outputSchema. Default tools: workspace, package_api,
  diagnostics, rename_symbol, symbol_references, search, file_context,
  vulncheck; `mcpTools` turns on file_metadata, context,
  file_diagnostics, references. Read at `GET` time.

## Proof and tools

- `crates/rgopls/tests/mcp.rs` records gopls (`RGOPLS_MCP_SERVER`,
  `RGOPLS_MCP_RECORD`) and compares: 5 scenarios, 60 requests, two
  gopls recordings byte-identical, rgopls equal.
- Marker `mcptools/`: search and workspace pass (8 runs in a row); the
  other 10 fail on tools refused as not built.
- Scratch probes (lost with the container): a Python driver that
  starts a server with `-mcp.listen=localhost:0`, initializes LSP over
  stdio, GETs the stream and posts raw bodies.

## Next

The other tools: package_api, diagnostics (workspace and file),
symbol_references, rename_symbol, file_context, file_metadata, context,
references, vulncheck. Each needs the LSP pieces it calls; diagnostics
need the analyzers gopls runs.
