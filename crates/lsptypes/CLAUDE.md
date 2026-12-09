# crates/lsptypes

The Go types gopls decodes the parameters of requests into, and Go's
`json.Unmarshal` into them. gopls decodes the parameters of a request
before it looks at anything else, and answers -32700 with the error of
`encoding/json` when a value anywhere in them has the wrong kind. An
editor sees that text, so the server here must decode the same way:
`decode` gives the tree of values Go would hold, or the text of Go's
error. The cancel handler of `crates/jsonrpc` reads its parameters with
it, and the server reads those of every method. gopls decodes the
editor's answer to a call of its own the same way, into the result
type of the method of its `protocol.Client`, and the table has those
five types too, each under `Client.` and the name of the method:
`Client.Configuration` is the `[]any` that answers
`workspace/configuration`. Three more types are there for what the `go`
command prints: `Go.Env`, the `map[string]string` gopls decodes the
output of `go env -json` into, `Go.List`, one package of
`go list -json` as `golang.org/x/tools/go/packages` reads it, and
`Go.ListM`, one module of `go list -m -json`. The `go` command prints
packages and modules one after the other, and `Stream` reads such a
text value by value, as Go's `json.Decoder` does.

- `Cargo.toml` inherits everything from the workspace. `json` reads the
  text, `protocol` reads a document URI as gopls does, `gosyntax` quotes
  strings as Go does. `recorded` and `stopwatch` are for the tests and
  the benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `encoding/json`.
- `tools/gofixtures/` is a Go program that asks gopls's own types. It
  writes `src/table/`, and it records what `json.Unmarshal` makes of
  parameters it builds. Its module path sits under
  `golang.org/x/tools/gopls`, which is what lets it import gopls's
  internal `protocol` package. `packages/list.go` in it is a copy of
  the type go/packages reads a package into, which has no exported
  name there. `unions.go` in it is written by
  `go run ./alts`, which reads the alternatives of each union from
  gopls's `tsjson.go`, where they are code and no data.

## Checking against Go

After changing the decoder, compare with Go itself:

```sh
cd crates/lsptypes/tools/gofixtures
GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . -records 600 > /tmp/lsptypes.tsv
cd ../../../..
LSPTYPES_GO_FIXTURES=/tmp/lsptypes.tsv cargo test --release -p lsptypes fixtures
```

The test passes without the variable, so the gate does not need Go for
it. `-records N` writes N parameter sets for each of the 78 types, and
as many streams for each of the three types that are read off one,
each read whole and for its first value alone, and `-seed S` makes
other ones. On 2026-12-09, with the types of `go list`, every answer
agreed for 50,400 records of seed 1 and 336,000 of seed 7. On 2026-12-08 every answer agreed for 42,000
records of seed 1 and 210,000 of seed 7, and with the five types of
answers for 225,000 of seed 11. Of the 210,000, 117,567 are
values compared field by field, 92,146 errors compared by their text,
and 287 inputs on which gopls panics.

`src/tests/seeds.tsv` is the part of that in the gate. To add a case,
append a line with the name of a type, a space and the parameters to a
file and run `go run . -answer < file`, then add its output to the
seeds. A plus sign after the name of the type asks for a stream, an
exclamation mark for the first value of one. When
a deliberate break of the code survives the gate, find or
write an input that catches it and add it there.

To move to another gopls, change the version in `tools/gofixtures/go.mod`
and run, in that directory, `go run ./alts > unions.go` and then
`go run . -tables ../../src/table`, and `rustfmt` on the files written.

## Speed and memory

```sh
cargo run --release -p lsptypes --example bench > /tmp/rust.txt
(cd crates/lsptypes/tools/gobench && GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . > /tmp/go.txt)
join -t "$(printf '\t')" /tmp/rust.txt /tmp/go.txt
```

On 2026-12-08, lowest median of five runs, nanoseconds to decode and
bytes of heap the decoded value holds:

| parameters | bytes of JSON | here | Go | held here | held in Go |
| --- | ---: | ---: | ---: | ---: | ---: |
| hover | 77 | 371 | 992 | 320 | 83 |
| completion item | 274 | 1,836 | 6,088 | 1,280 | 655 |
| code actions, 20 diagnostics | 5,596 | 17,076 | 63,848 | 12,464 | 6,390 |
| initialize, every capability | 5,287 | 14,198 | 38,880 | 11,520 | 2,380 |
| change, whole file | 119,395 | 146,353 | 471,761 | 106,349 | 106,597 |
| `net/http` as `go list` prints it, 200 times in a stream (2026-12-09) | 944,600 | 2,906,546 | 5,876,077 | 4,249,600 | 1,552,560 |

Decoding is 2.7 to 3.7 times as fast as Go's. The decoded value is
larger than Go's for small parameters, because every place in the tree
is 32 bytes whatever it holds, and a `bool` of Go's is one. It lives
for one request, so this was left. Two things were measured and are in:
looking a member up by its exact name before folding case (9 to 19
percent fewer instructions), and not trying an alternative of a union
that the kind of the value rules out (5 percent fewer on the code
actions). What a profile shows next: decoding each member name to a
string before it is compared takes a quarter of the code action case,
and the places could be 16 bytes with 32-bit indices and the strings in
a table of their own. The packages of a stream hold 2.7 times what
Go's hold, because a struct of 33 fields takes 33 places whatever was
read into it. A reader of a stream uses each package and lets go of it
before the next, so one package is held at a time.

## Differences from Go, on purpose

- Nesting is limited to 1,000 levels, as everywhere in `crates/json`.
- Text that is no JSON is not looked at: `crates/jsonrpc` has refused the
  whole message before, as Go does. Decoding such text here gives an
  error with Go's wording for the syntax, at the place where the
  decoder met it.
