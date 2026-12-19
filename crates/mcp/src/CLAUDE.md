# crates/mcp/src

- `lib.rs` declares the modules and exports the public names.
- `client.rs` is `Client`, who connects, and `Session`: the SDK's
  `Client.Connect` over its `SSEClientTransport`, and
  `ClientSession.CallTool`. `Pending` is a call without its answer.
- `content.rs` is `Content` and the decoding of a tool's result: the
  SDK's `CallToolResult.UnmarshalJSON` and `contentFromWire`.
- `fault.rs` is `SessionError`.
- `http.rs` is the little of HTTP/1.1 the transport needs: `Head`, the
  first line and the headers of a message, `Body`, which reads a body
  that comes in chunks, has a length or runs to the end, and
  `write_chunk`.
- `sse.rs` reads events as the SDK's `scanEvents` does and writes them
  as its `writeEvent` does.
- `stub.rs` is `Stub`, a server for tests that speaks the transport as
  the SDK's `SSEHandler` does: it hands each posted message to the test
  and sends the events the test tells it to. `Script` holds what else it
  does: refuse the `GET` or a post, name the first event otherwise, or
  end the stream at once. It is not behind `cfg(test)` because the tests
  of `crates/marker` use it too.
- `serve.rs` is `serve`, the server side of the transport as the SDK's
  `SSEHandler` serves it behind Go's `net/http`: a `GET` starts a
  session and holds its stream, each `POST` to the path the first event
  names is a message, answered `202` or with Go's `http.Error` for a bad
  content type, a missing or unknown session, another method, or
  another host than a loopback one on a loopback address.
- `session.rs` is `Session`, what the SDK's `ServerSession` and `Server`
  answer each message with, and `Host`, what the program that serves
  supplies: its name, its `Tool`s, the call of one (`Done` hears how it
  ended) and the date of an answer.
- `methods.rs` is what is checked of a message before a session answers
  it: `check`, the SDK's `checkRequest` on its table of methods, and
  `newer_protocol`, its `validateRequestMeta` for a call that names
  the protocol of 2026-07-28 in `_meta`.
- `schema.rs` is `check`, the arguments of a call against the input
  schema of its tool, as `jsonschema-go` v0.4.3 checks them and with its
  words, the values printed as Go's `%v` prints what they decode to.
- `watch.rs` is `watch`, which reads what a server logs and finds the
  address it serves MCP on.
- `tests.rs` holds the tests of the client: the comparison with the Go
  SDK's client, what this client does on its own account, and the run
  against a real server.
- `wire_tests.rs` holds the tests of `http.rs`, `sse.rs`, `stub.rs` and
  `watch.rs`.
- `testdata/client.jsonl` holds what the Go SDK's client did in each
  scenario: one JSON object a line, with the script of the server
  (`get`, `first`, `silent`, and for each posted message a step with
  `reply`, `status` and `close`), the tool `calls`, what the client
  `sent`, and the `outcomes` of connecting and of each call.

## What the code alone does not show

- The session runs on the thread that calls it. One more thread reads
  the events and hands them over a channel, so a call can wait with a
  limit. `Session::begin_tool` and `Session::poll_tool` split a call, so
  that the marker runner can keep answering the language server while a
  tool runs: gopls may ask the editor something before the tool answers.
- A message is taken in only while a call waits. What the server asks
  then is answered as the SDK's client answers it when it is set up
  without handlers: `ping` and `roots/list` get a result, the rest an
  error.
- Once a post fails or the stream of events ends, the session is over:
  the call that met the failure reports it as `calling "<method>":
  <why>`, and every later call reports `connection closed: calling
  "<method>": client is closing: <why>` without sending anything. That
  is what the SDK does, and why a refused `server/discover` makes
  `initialize` fail with the second form.
- A session has no end of its own. The thread that reads the events
  ends with the stream, which is when the server goes. Upstream closes
  its session after the editor has shut the server down, and posts
  nothing for it.
- An event that is no JSON-RPC message ends the session as in the SDK,
  but the words about the JSON are those of `crates/json`: the SDK has a
  decoder of its own. The test compares such an outcome up to those
  words.
- The status in `failed to write: 404 Not Found` is the status line of
  the server, as in Go. `failed to connect: Not Found` shows the words
  of that line where Go shows its own words for the code; they are the
  same for every server that words a status as Go does.
- The stub checks what the SDK's handler checks of a post: the content
  type, then the session in the path.
- The server sends the events of a session from the thread of its
  `GET`, which takes them from a channel: an answer of the host may come
  from any thread. A thread that reads the `GET`'s connection ends the
  stream when the client hangs up.
- Where gopls walks a Go map for an error (the extra properties of an
  object, the properties checked in turn), the server goes by sorted
  names, so its answer is one of those gopls gives.
