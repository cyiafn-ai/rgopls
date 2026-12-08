# crates/gosyntax

The Go front end of the language server: tokens, the scanner, the decoding
and quoting of literals, the syntax tree and the parser. The printer will
join them.

- `Cargo.toml` inherits everything from the workspace. `gounicode` supplies
  Go's character classes and UTF-8 decoding. `txtar` and `goregexp` are for
  tests only: the corpus test reads the vendored marker archives, and the
  parser's error tests match messages with the patterns upstream wrote.
  `goregexp` itself depends on this crate, which cargo allows for a
  dev-dependency. `stopwatch` is for the benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `go/scanner` and
  `go/parser`: `main.go` is the program. It is its own Go module.
- `tools/gofixtures/` is a Go program that records what `go/parser` makes
  of many texts: `main.go` parses, prints and hashes, `seeds.go` holds the
  texts the gate compares on, and `depths.go` holds the sources that nest
  to any depth and finds where Go's nesting limit stops each.

Every keystroke goes through this crate, so it follows two rules. A token is a
kind and a byte range, never a copy of text. Valid source allocates nothing
per token.

Each module is a port of a Go package, and its tests are that package's tests.
A deliberate difference from Go is written down in the `CLAUDE.md` of the
module that has it.

## Checking the parser against Go

The behaviour to match is `go/parser` of Go 1.27. The gate compares the
parser with Go's recorded answers for the seeds in `tools/gofixtures/seeds.go`
without needing Go. After a change to the parser, the tree or the scanner,
compare on a large recorded file too:

```sh
cd crates/gosyntax/tools/gofixtures
G=$(go env GOMODCACHE)/golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64/src
GOTOOLCHAIN=go1.27.0 go run . $G/go/parser $G/go/printer/testdata \
    $G/internal/types/testdata $G/go/scanner $G/go/ast > /tmp/goparser.tsv
GOSYNTAX_PARSER_FIXTURES=/tmp/goparser.tsv \
    cargo test --release -p gosyntax fixtures_agree
```

The tool takes each Go file under the directories, each string literal of
their `_test.go` files and each seed, and edits them at random until it has
`-n` texts (120,000 unless given). `-seed` picks other edits. For each text
it records the hash of Go's answer in nine modes: the whole tree with every
position, and the errors. To see the answer itself for one text, pipe the
text to `go run . -dump f4`. The mode names are in `main.go`.

After adding a seed, record the gate's file again. The second command
does the same for a row added to `depths.go`:

```sh
GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/parser/tests/seeds.tsv
GOTOOLCHAIN=go1.27.0 go run . -depths > ../../src/parser/tests/depths.tsv
```

On 2026-12-08 the parser agreed with Go on all 120,000 texts of the command
above in all nine modes, and on 200,000 more from `-seed 2 -n 200000` with
`$G/go/types` and `$G/cmd/compile/internal/syntax` added: 2,880,000 answers.

## Benchmark

```sh
G=$(go env GOMODCACHE)/golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64/src
F="$G/cmd/compile/internal/ssa/rewriteAMD64.go $G/net/http/server.go \
    $G/go/parser/parser.go $G/sort/sort.go"
cargo run --release -p gosyntax --example bench -- $F > /tmp/rust.tsv
(cd crates/gosyntax/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . $F > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. `scan` reads every
token and `parse` builds the tree in the mode gopls parses in. `retained`
is the bytes of heap the tree and the line table hold, and `grown` is how
much the peak memory of the process rises while the first file is parsed.
The work of a line is tokens or identifiers, and both programs must print
the same work.

The lowest median of five runs a side, alternating, on 2026-12-08 (4 cores,
load 1.0; a median moved by up to 50% between runs, so compare lowest with
lowest):

| case | Rust | Go | Go / Rust |
| --- | --- | --- | --- |
| parse `rewriteAMD64.go`, 2.6 MB | 16.2 ms | 64.9 ms | 4.0 |
| parse `server.go`, 139 kB | 690 µs | 2,234 µs | 3.2 |
| parse `parser.go`, 75 kB | 498 µs | 1,646 µs | 3.3 |
| parse `sort.go`, 11 kB | 32 µs | 124 µs | 3.9 |
| scan `server.go` | 369 µs | 899 µs | 2.4 |
| retained `rewriteAMD64.go` | 6.8 MB | 24.5 MB | 3.6 |
| retained `server.go` | 222 kB | 846 kB | 3.8 |
| grown `rewriteAMD64.go` | 7.7 MB | 29.2 MB | 3.8 |

The scanner bounds the parser: scanning is about half of a parse (369 of
690 µs on `server.go`), and `Scanner::scan` and `Cursor::next` lead the
instruction counts of `valgrind --tool=callgrind`. A faster parse needs a
faster scanner first.
