# crates/jsonrpc/src/tests

- `mod.rs` declares the test modules and has what the two comparisons
  share: `parts`, which writes a message in the form that
  `../../tools/gofixtures` writes for Go, and `marshalled`, which writes
  the message back, or `-` where Go would rewrite its JSON text.
- `messages.rs` compares `decode` and `Frame::message` with Go's
  `DecodeMessage` and `json.Marshal`: with `messages.tsv` in the gate, and
  with a file of 108,000 answers when `JSONRPC_MESSAGES` names one.
- `frames.rs` compares `Reader` with Go's header stream: with `frames.tsv`
  in the gate, and with a file of 59,000 answers when `JSONRPC_FRAMES`
  names one.
- `talks.rs` compares `Conn` with Go's connection on scripts of calls,
  notifications and arriving messages: with `talks.tsv` in the gate, and
  with a file of 40,000 answers when `JSONRPC_TALKS` names one. It runs a
  script on one thread, a message at a time.
- `ends.rs` is Go's `jsonrpc2_test.go` (`TestCall`), two ends on threads
  that call each other over pipes, and tests of what Go has no answer
  for: a wait with a limit, calls on a closed end, a handler that closes
  its end, a writer that fails or holds bytes back until it is flushed.
  No test there waits without a limit, so that a broken connection
  fails it instead of hanging it.
- `wire.rs` is Go's `wire_test.go` (`TestIDFormat`, `TestIDEncode`,
  `TestIDDecode`, `TestErrorEncode`, `TestErrorResponse`), and tests of
  what recorded answers cannot show: the header a frame writes, reuse of
  a frame and a reader, input that fails with an I/O error.
- `messages.tsv`, `frames.tsv` and `talks.tsv` are Go's answers for the seeds of the
  recorder. They are written by that program with `-seeds`, never by
  hand. See `../../CLAUDE.md`.

Go's `serve_test.go` tests the listener, which this crate does not have
yet.
