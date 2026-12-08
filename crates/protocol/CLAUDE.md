# crates/protocol

Places in a file as the Language Server Protocol names them, computed as
gopls computes them. The server will answer with these values and the test
client reads them, so both use this crate. It is a port of the position, URI
and edit code of `golang.org/x/tools/gopls/internal/protocol`, and of
`diff.Apply` from `golang.org/x/tools/internal/diff`.

- `Cargo.toml` inherits everything from the workspace. `gounicode` decodes
  UTF-8 as Go does and knows Go's letters, `gosyntax` quotes the bytes of
  a broken escape in an error as Go does, `gopath` cleans a file path as
  Go does.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records gopls's answers. Its
  module path sits under `golang.org/x/tools/gopls`, which is what lets it
  import an internal package.

## Checking against Go

After changing anything here, compare with gopls itself:

```sh
(cd crates/protocol/tools/gofixtures && GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod \
    go run . 400 > /tmp/protocol.tsv)
PROTOCOL_GO_FIXTURES=/tmp/protocol.tsv cargo test -p protocol fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 66,280 answers agreed, 6,018 of them for
`ParseDocumentURI` and 6,826 for `Clean`, `DirPath` and `filepath.Base`
of the URIs it accepts. `src/cases.tsv` is 446 lines of that output, picked so
that each kind of question and each error is in the gate, and so that the
gate fails when a line of the code is broken on purpose. When a break
survives the gate, find a line of the Go output that catches it and add
it to that file.

## Differences from Go, on purpose

- `path_of` reads the `file://` form only. Go also takes `file:/path` and
  `FILE:///path`, and rejects a malformed host; gopls only ever asks for
  the path of a URI it made itself, which is `file:///path`.
- A path is text. A URI whose escapes spell bytes that are not UTF-8 is an
  error, where Go returns the bytes.
- `uri_from_path` reads a path as a Unix path. On Windows gopls also turns
  `\` into `/`.

## Not here yet

The diff algorithm that makes edits. Add it here when it is used.
