# crates/jsonrpc

JSON-RPC 2.0 messages and the `Content-Length` framing of the Language
Server Protocol: the wire half of Go's
`golang.org/x/tools/internal/jsonrpc2`, the package gopls reads and writes
every message with. The server and the fake editor of the tests both
build on it. It accepts and rejects what the Go package does, words every
error the same, and writes the same bytes.

- `Cargo.toml` inherits everything from the workspace. `json` scans the
  messages and writes strings and numbers, `gosyntax` quotes text in
  errors as Go does, `gounicode` trims header lines as Go does.
  `recorded` and `stopwatch` are for the tests and the benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `jsonrpc2`.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 107,000 messages, or with `-frames` of 55,000 streams of framed
  messages. Nothing in the gate builds it.

Both Go programs are their own modules, named
`golang.org/x/tools/rgopls...`: the package is internal to
`golang.org/x/tools`, and Go lets a module import it only if the module's
path is under that one.

What is not here yet: the connection that numbers calls, waits for their
responses and hands requests to a handler (`conn.go`, `handler.go` and
`serve.go` in Go). It comes with the server's lifecycle.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/rpcmessages.tsv)
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -frames > /tmp/rpcframes.tsv)
JSONRPC_MESSAGES=/tmp/rpcmessages.tsv JSONRPC_FRAMES=/tmp/rpcframes.tsv \
    cargo test --release -p jsonrpc agree
```

The tests pass without the variables, so the gate does not need Go for
them. On 2026-12-08 every answer agreed: 107,348 messages, of which
12,287 are read with every part and, where Go copies the JSON text of
the parameters as it is, written back with the same bytes, and the rest
refused with the same error text; and 55,257 streams, with every
message read from them and the error that ends each.

The gate has a small part of this without Go. `src/tests/messages.tsv` and
`src/tests/frames.tsv` hold Go's answers for the seeds of the recorder.
Write them again after adding a seed, and never edit them:

```sh
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
    > ../../src/tests/messages.tsv && GOTOOLCHAIN=go1.27.0 go run . -frames -seeds \
    > ../../src/tests/frames.tsv)
```

A seed in the Go source that needs a `\u` escape inside its JSON must be
written so that the escape reaches the file: a tool that decodes escapes
on the way turns it into the character, and the seed then tests something
else.

## Speed against Go

After changing how messages are read or written, or the scanner and the
string decoder in `crates/json`, measure before and after, and against Go:

```sh
cargo run --release -p jsonrpc --example bench > /tmp/rust.tsv
(cd crates/jsonrpc/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. On 2026-12-08, lowest
median of five runs, in nanoseconds:

| case | Rust | Go | Go / Rust |
| --- | ---: | ---: | ---: |
| `decode/hover` | 382 | 1,635 | 4.3 |
| `read/hover` | 32,012 | 122,359 | 3.8 |
| `encode/hover` | 85 | 2,047 | 24.1 |
| `decode/change` | 118,507 | 328,307 | 2.8 |
| `read/change` | 8,578,171 | 24,383,970 | 2.8 |
| `encode/change` | 6,203 | 608,967 | 98.2 |
| `decode/list` | 173,194 | 405,111 | 2.3 |
| `read/list` | 12,092,242 | 27,029,693 | 2.2 |
| `encode/list` | 6,279 | 662,218 | 105.5 |

A `read` case is 64 messages. An `encode` case writes a message whose
parameters or result are already JSON text, so it times the framing and
not the making of a result: this crate copies the text into the frame,
and Go passes over it three times, in `json.Marshal` of the message, of
its wire form and of the raw text. The machine these were taken on is noisy, so
compare lowest medians of several runs and back a change with instruction
counts from `valgrind --tool=callgrind`.

Why it is fast: a message is scanned once and nothing is built. The
parameters and the result stay the bytes they arrived as, a string
without an escape is borrowed, and a frame is written into one buffer
that is reused, header included, so sending is one write. Go decodes into
a struct, copies each raw part, and marshals through reflection.

What bounds it: reading the change notification is 1 GB/s, because the Go
source in it has an escape every seven bytes and each one ends a run of
plain bytes. Testing eight bytes at a time took a third of the
instructions off that case (291 to 194 million for 200 messages); when
the stop byte was then searched a byte at a time, the count went up
instead, to 328 million.

## Differences from Go, on purpose

- Parameters, a result and error data are the JSON text of the message,
  and `Frame::message` writes them back as they are. Go's `json.Marshal`
  rewrites such text: it drops white space between tokens and escapes
  `<`, `>`, `&`, U+2028 and U+2029. Text that `crates/json` wrote needs
  no rewriting. Bytes that are not UTF-8 become U+FFFD here; Go passes
  them on.
- Nesting is limited to 1,000 levels, as everywhere in `crates/json`; Go
  allows 10,000.
- A reader grows the buffer of a body with what arrives; Go allocates
  what the header announces before it reads, up to 2 GiB.
