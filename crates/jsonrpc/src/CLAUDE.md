# crates/jsonrpc/src

- `lib.rs` declares the modules and re-exports the public names.
- `id.rs` is `Id`, the number or name that ties a response to its call,
  and its two printed forms, Go's `%v` and `%q`.
- `message.rs` is `Message` and its three kinds, `Call`, `Notification`
  and `Response`, `Request`, which is a call or a notification as a
  handler gets it, and `ResponseError`.
- `decode.rs` is `decode`, Go's `DecodeMessage`: one scan of the body with
  `json::members`, which reads each member the way Go's `encoding/json`
  fills the field of that name.
- `frame.rs` is `Frame`, the buffer a message is written into behind its
  `Content-Length` header: Go's `MarshalJSON` of the three kinds and the
  header stream's `Write`.
- `read.rs` is `Reader`, the header stream's `Read`: header lines up to an
  empty one, then a body of the announced length.
- `conn.rs` is `Conn`, one end of a connection, and `Pending`, a call
  without its answer yet: Go's `conn.go`.
- `fault.rs` holds `DecodeError`, `ReadError` and `Stop`, with Go's text,
  and `CallError`.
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
