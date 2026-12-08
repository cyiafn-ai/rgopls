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
- `wire.rs` is Go's `wire_test.go` (`TestIDFormat`, `TestIDEncode`,
  `TestIDDecode`, `TestErrorEncode`, `TestErrorResponse`), and tests of
  what recorded answers cannot show: the header a frame writes, reuse of
  a frame and a reader, input that fails with an I/O error.
- `messages.tsv` and `frames.tsv` are Go's answers for the seeds of the
  recorder. They are written by that program with `-seeds`, never by
  hand. See `../../CLAUDE.md`.

Go's `jsonrpc2_test.go` and `serve_test.go` test the connection, which
this crate does not have yet.
