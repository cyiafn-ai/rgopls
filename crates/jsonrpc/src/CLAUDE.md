# crates/jsonrpc/src

- `lib.rs` declares the modules and re-exports the public names.
- `id.rs` is `Id`, the number or name that ties a response to its call,
  and its two printed forms, Go's `%v` and `%q`.
- `message.rs` is `Message` and its three kinds, `Call`, `Notification`
  and `Response`, `Request`, which is a call or a notification as a
  handler gets it, and `ResponseError`.
- `decode.rs` is `decode`, Go's `DecodeMessage`: one scan of the body with
  `json::members`, which reads each member the way Go's `encoding/json`
  fills the field of that name. `json::is_field` is the way Go matches a
  member to a field.
- `frame.rs` is `Frame`, the buffer a message is written into behind its
  `Content-Length` header: Go's `MarshalJSON` of the three kinds and the
  header stream's `Write`.
- `read.rs` is `Reader`, the header stream's `Read`: header lines up to an
  empty one, then a body of the announced length.
- `conn.rs` is `Conn`, one end of a connection, and `Pending`, a call
  without its answer yet: Go's `conn.go`. A `Pending` shares the list
  of open calls with its `Conn` and borrows nothing, so a caller can
  keep it and look for the answer later (`wait_for`). `Conn::skip` takes the id of
  a call that is never written, for a caller that gives a call up
  before it is sent, as Go does when the context is done already.
- `queue.rs` is `Queue`, the requests that have arrived and are not
  answered yet, and `Job`, one of them: Go's `handler.go` with gopls's
  `protocol.Handlers` and `protocol.ServerHandler` around it.
- `cancel.rs` reads the parameters of a `$/cancelRequest` as gopls's
  `protocol.CancelHandler` does: `lsptypes::decode` reads them into
  gopls's `CancelParams`, with Go's errors, and an id that is neither a
  number nor a string is refused with the value as Go's `%v` prints it,
  which `lsptypes::gofmt` does.
- `fault.rs` holds `DecodeError`, `ReadError` and `Stop`, with Go's text,
  and `CallError`. `Mismatch` is the error of `encoding/json` for a
  value of the wrong kind, and `Place` names the Go type or struct field
  it was meant for. Both are public, so that a server words the same
  error for the parameters of its own methods.
- `tests/` holds the tests.

## What Go's decoding does, and this copies

`DecodeMessage` unmarshals into a struct with the fields `jsonrpc`, `id`,
`method`, `params`, `result` and `error`, so these rules of Go 1.27's
`encoding/json` decide what a message is:

- The text must be one JSON value before anything else counts, so a syntax
  error anywhere wins over every other error.
- A member belongs to a field if the names are equal under
  `strings.EqualFold`: case does not count, and U+017F is an `s`. U+212A
  is a `k`, which no field has. Underscores and dashes count.
- Members are read in the order written. A repeated member is read again:
  the last `id` wins, and a second `error` object adds its members to the
  first.
- `null` clears `id`, `params`, `result`, `error` and an error's `data`,
  and leaves `method`, `code` and `message` as they were. `"jsonrpc":null`
  is the version `""`, which is refused.
- The first value of the wrong kind is the error, and it names the members
  as the message spelled them (`wireCombined.ERROR.Code`). `id` and
  `jsonrpc` are read by functions of their own in Go, so their errors name
  no member. A code that is a number and no 64-bit integer is shown.
- An id is a 64-bit integer written without fraction or exponent, or else
  a string. The empty string is the id `0`.
- A message with a method is a call if it has an id and a notification if
  not; `result` and `error` are dropped. Without a method it is a response
  if it has an id, and else the error `JSON RPC invalid request`. `null`,
  `{}` and `{"jsonrpc":"2.0"}` are that error.

The header stream trims each line with `strings.TrimSpace`, which knows
Unicode white space, ends the headers at a line that is empty after that,
takes the name before the first colon as it is (`Content-Length :` is
another header), and parses the value with `strconv.ParseInt(v, 10, 32)`.
The last `Content-Length` counts. `str::parse::<i32>` accepts the same
texts as that `ParseInt` call, and `str::parse::<i64>` the same as Go for
an id, which is why no parser is written here.

## What Go's connection does, and this copies

- Calls are numbered from 1 in the order they are made.
- A response goes to the call with its id. Calls are keyed by id, and a
  call's id is a number, so a response whose id is a string answers no
  call, and neither does the id `""`, which is the number 0. A response
  no call waits for is dropped without a word, and so is a second
  response to one call.
- A response with an error fails the call, also when it has a result.
  One with neither, or with `null`, is an empty result.
- An answer to a notification is not sent. `Conn` leaves that to the
  handler, which has no id to answer with.
- Nothing stops a handler from answering twice, and both go out. gopls
  wraps its handler to forbid it.
- Any failure to read or decode a message ends the connection with that
  error. gopls then exits. The end of input is such an error, with the
  text `failed reading header line: EOF`.
- A handler runs before the next message is read.

## What gopls's handlers do, and the queue copies

- The thread that reads never runs a handler. It queues each request
  and reads on, and it deals with a `$/cancelRequest` itself.
- Requests start in the order they arrived, calls and notifications
  alike, and one starts when the one before it is answered or has
  released its turn (`jsonrpc2.Async`). A notification is "answered"
  when its handler returns.
- A call can be cancelled from its arrival to its answer. One entry is
  kept for an id: a second call with the same id takes the entry over,
  and the answer to either removes it, so the other can no longer be
  cancelled.
- A call that was cancelled before its turn is answered with -32800,
  `JSON RPC cancelled`, and its handler does not run. One that was
  cancelled while it ran is answered with that error if its handler
  made a result, and with the handler's error if it made one. A Go
  handler that gives up returns the error of its context, so that
  answer is code 0, `context canceled`. `Queue::work` leaves the first
  of these to its handler, which asks `Job::is_cancelled` before it
  starts: gopls's own handlers for `gopls/handshake` and
  `gopls/sessions` sit in front of that check and answer a cancelled
  call all the same.
- A handler that returns `None` to `Queue::work` ends the work with no
  answer and with the turn taken, so nothing that waits is handled.
  That is gopls after `exit`: the process ends there.
- Cancelling an id that no call has, or a call that is answered, does
  nothing. A notification cannot be cancelled.
- The parameters of `$/cancelRequest` decode into a struct with one
  field, `id`, of any type. A member is that field if its name is `id`
  in any case, and the last one counts. A number is a float there, so
  the id is the float without its fraction: `1.9` names 1, and an
  integer beyond 2^53 names the float nearest to it. A string names the
  id of that text, and the empty string the id 0.
- Anything else is answered with -32700 if the message has an id, and
  with nothing if not: `JSON RPC parse error: request ID <nil>
  malformed` with the value as Go's `%v` prints it, the error of
  `encoding/json` for parameters that are no object, or its error for a
  number in `id` that no float holds, which names the way to the
  number.
- A `$/cancelRequest` with an id is answered `null`, at once.
- The end of the connection stops nothing: requests that wait are still
  handled, and their answers are still written. gopls exits then, so
  whether they are is a race there.

## Invariants

- A `Message` borrows from the body it was decoded from, and a body
  borrows from its `Reader` until the next read. Copy what must live
  longer (`Id::into_owned`, `Cow::into_owned`).
- `params`, `result` and `data` are either empty or one whole JSON value
  that the scanner has checked, with no white space around it.
  `json::parse` on them fails only for nesting beyond its limit, which
  the scanner shares.
- A `Frame` holds text. What a caller's closure appends must be one JSON
  value; the frame does not check it.
- `Conn` has two locks and never holds both. The one for writing is held
  while a caller's closure appends its JSON text, so that closure must
  not send on the same connection.
- `Frame` keeps 32 bytes free in front of the body and writes the header
  into their end, so header and body are one slice and one write.
- `Queue` has one lock, and never holds it while it writes to the
  connection or while a handler runs.
- The calls that can still be cancelled are kept in a tree by id, one
  for an id, so a call is added, found and forgotten in a few steps
  however many wait. An editor can send thousands before the first is
  answered. A list cost a search through all of them for each.
- At most one request that has started holds the turn: `State::busy`.
  A `Job` knows whether it has given the turn up, so `Queue::finish`
  after `Queue::release` does not take the turn from a later request.
- Every `Job` that `Queue::next` hands out goes to `Queue::finish`, or
  the queue stays busy for ever.
