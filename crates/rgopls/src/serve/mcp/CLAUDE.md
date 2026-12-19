# crates/rgopls/src/serve/mcp

`-mcp.listen`: gopls's `internal/mcp`, the tools of the editor's session
served over MCP beside it. `crates/mcp` is the transport and the
protocol; this is the host it asks and the tools.

- `mod.rs` is `Gopls`, the host: a tool runs on the thread that answers
  the editor as an `Errand`, a notification `rgopls/errand` in the queue
  of the editor's requests whose parameters are the ticket of a closure
  kept in `Errands` (on `Link`), so it sees the session as the requests
  before it left it. `listen` binds the address with gopls's refusals,
  and `listening` and `EXITING` are what gopls logs on its standard
  error.
- `tools.rs` is the tools: their names, descriptions and schemas as
  gopls offers them, `enabled`, which of them a session offers under
  the setting `mcpTools` (read when the `GET` comes, as gopls's
  `NewServer` reads it), and `call`, which runs one.
- `workspace.rs` is `go_workspace`: what each view builds, from which
  `go.mod` files and modules, or of the views about `dir`.
- `search.rs` is `go_search`: the workspace symbols of the query, one a
  line with the kind as gopls names it (`Type` for a class).

## Differences from gopls

- Of the tools only `go_workspace` and `go_search` are built. A call of
  another tool that the session offers fails with `rgopls: the MCP tool
  <name> is not built yet`.
- gopls runs each call of a tool on a goroutine of its own, beside the
  editor's requests. Here calls take their turn in the queue of those
  requests, so their answers come in order.
- An address that cannot be bound is refused in Go's words for the
  errors Rust tells apart: an address in use, one not on this machine,
  no permission, no port. Any other failure is worded as a host that
  does not resolve, without the name server Go names.
- With `-mcp.listen` gopls cancels the editor's session when the MCP
  server fails after it started. Here it cannot fail once it listens.
