# crates/jsonrpc

JSON-RPC 2.0 as gopls speaks it: the messages, the `Content-Length`
framing of the Language Server Protocol, the connection that numbers
calls and hands requests to a handler, and the queue that handles
requests one at a time while the reader goes on reading, so that a
`$/cancelRequest` reaches a call that waits or runs. It is Go's
`golang.org/x/tools/internal/jsonrpc2`, the package gopls reads and writes
every message with, and the handlers of `gopls/internal/protocol` that
gopls puts around its server. The server and the fake editor of the tests
both build on it. It accepts and rejects what the Go packages do, words
every error the same, and writes the same bytes.

- `Cargo.toml` inherits everything from the workspace. `json` scans the
  messages and writes strings and numbers, `gosyntax` quotes text in
  errors as Go does, `gounicode` trims header lines as Go does,
  `lsptypes` decodes the parameters of `$/cancelRequest` as Go does.
  `recorded` and `stopwatch` are for the tests and the benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `jsonrpc2`.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 108,000 messages, with `-frames` of 59,000 streams of framed
  messages, with `-talks` of 40,000 scripted exchanges over a
  connection (`talk.go`), or with `-queues` what gopls's own handlers
  make of 40,000 scripts of requests and cancellations (`queue.go`).
  Nothing in the gate builds it.

Both Go programs are their own modules, named
`golang.org/x/tools/gopls/rgopls...`: `jsonrpc2` is internal to
`golang.org/x/tools` and `protocol` to `golang.org/x/tools/gopls`, and Go
lets a module import an internal package only if the module's path is
under the path of the package's module.

What is not here yet: Go's `serve.go`, the listener for connections from
other processes. It comes with the daemon mode of the server.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/rpcmessages.tsv)
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -frames > /tmp/rpcframes.tsv)
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -talks > /tmp/rpctalks.tsv)
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -queues > /tmp/rpcqueues.tsv)
JSONRPC_MESSAGES=/tmp/rpcmessages.tsv JSONRPC_FRAMES=/tmp/rpcframes.tsv \
    JSONRPC_TALKS=/tmp/rpctalks.tsv JSONRPC_QUEUES=/tmp/rpcqueues.tsv \
    cargo test --release -p jsonrpc agree
```

The tests pass without the variables, so the gate does not need Go for
them. On 2026-12-08 every answer agreed: 108,150 messages, of which
12,364 are read with every part and, where Go copies the JSON text of
the parameters as it is, written back with the same bytes, and the rest
refused with the same error text; 58,866 streams, with every
message read from them and the error that ends each; 40,034 scripts,
with every byte the connection sent, the end of each of its 31,258 calls
and the error that ended it; and 40,059 scripts for the queue, with
every byte sent for their 122,954 requests and 105,602 cancellations and
where each request was when its script ended.

The gate has a small part of this without Go. `src/tests/messages.tsv`,
`src/tests/frames.tsv`, `src/tests/talks.tsv` and `src/tests/queues.tsv`
hold Go's answers for the seeds of the recorder. Write them again after
adding a seed, and never edit them:

```sh
(cd crates/jsonrpc/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
    > ../../src/tests/messages.tsv && GOTOOLCHAIN=go1.27.0 go run . -frames -seeds \
    > ../../src/tests/frames.tsv && GOTOOLCHAIN=go1.27.0 go run . -talks -seeds \
    > ../../src/tests/talks.tsv && GOTOOLCHAIN=go1.27.0 go run . -queues -seeds \
    > ../../src/tests/queues.tsv)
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
| `serve/hover` | 33,596 | 475,489 | 14.2 |
| `queue/hover` | 163,694 | 772,832 | 4.7 |

A `read` case is 64 messages, and so is `serve/hover`: a connection reads
64 hover requests and answers each with a result that is already JSON
text. Here that costs what reading and writing cost, 525 ns a request. In
Go it is 7.4 microseconds, twice what its reading and writing take; the
rest is not profiled, and the code between the two is the labels, spans
and metrics that `conn.go` makes for every request.

`queue/hover` is the same 64 requests with a `Queue` behind the
connection, as gopls serves: one thread reads and a second answers. That
costs 2.6 microseconds a request here and 12 in Go. Of the 2.6, 0.55 is
the reading and writing of `serve/hover`, 0.15 is the queue itself, which
copies the request and takes its lock three times (700 ns a request when
one thread does both halves), and the rest is the hand-off: the thread
that answers is faster than the one that reads, so it goes to sleep
after every request and is woken for the next, two system calls. A
request that arrives while another is handled wakes nobody; that took the
one-thread figure from 840 ns to 650. Letting the second thread spin for
a moment before it sleeps would take most of the rest off this case and
nothing off a request that arrives alone, which is what an editor sends,
so it is not done.

The calls that can be cancelled are in a tree by id. They were in a
list, which every arriving and every answered call searched to its end:
`rgopls` under callgrind took 93.2 million instructions for 2,000 hover
requests that arrive before the first is answered, 63% of them in that
search, and takes 26.6 million with the tree. For 2,000 requests that
each wait for the answer before, the tree costs 88 instructions a
request more than the list (24.80 against 24.62 million).

An `encode` case writes a message whose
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
- A call ends with `CallError::Closed` when the connection stops reading,
  and a call on such a connection is refused. In Go both wait until
  their context ends.
- `Conn::close` does not interrupt a read. Go closes the stream, which
  does. A handler closes the connection here, and `Conn::serve` returns
  when the handler does.
- No spans, labels or metrics are made for a message. gopls shows them
  on its debug page; they come back when rgopls has one.
- A handler returns its answer, and `Queue::finish` takes the request
  with it, so a request cannot be answered twice. Go checks both at run
  time and panics (`MustReplyHandler`). A request that is never given to
  `finish` holds the queue for ever here.
- A result nested more than 10,000 levels deep, counting the response
  around it, is not sent, as Go's encoder refuses it and gopls then
  answers nothing. `Queue::finish` returns gopls's words for that, which
  the server logs as gopls does.
- `Queue::release` twice is once. Go's `jsonrpc2.Async` panics the
  second time.
- With one thread that handles, answers go out in the order of the
  requests. Go lets the next handler start before the answer of the last
  is written, so two answers can swap. The recorder makes Go wait there.
- A `$/cancelRequest` whose id is a number beyond 64 bits names the
  least 64-bit integer, which is what Go's conversion gives on amd64. On
  arm64 Go gives the greatest or the least.
