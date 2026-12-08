# crates/gomodfile

`go.mod` and `go.work` files as Go reads and prints them: a port of
`golang.org/x/mod/modfile` at v0.41.0, the release gopls v0.24.0 is built
with. gopls parses these files for diagnostics, hover, links, code lenses
and formatting, and its test notes in them are found through the same
parser, so positions, error messages and printed output must be Go's.

The crate has the syntax half: `read.go` and `print.go`. The directives
(`rule.go`, `work.go`) are built on it.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes a
  character in an error message as Go does, `gounicode` says which
  characters are printable or white space, `txtar` is for tests only: it
  opens the marker tests, and `stopwatch` is for the benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `modfile`. It is its
  own Go module too.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 120,000 texts. It is its own Go module, because it imports
  `golang.org/x/mod`. Nothing in the gate builds it.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modfile.tsv)
GOMODFILE_FIXTURES=/tmp/modfile.tsv cargo test --release -p gomodfile fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 120,000 answers agreed: 94,849 trees with every
position, token, comment and the formatted file, and 25,151 errors with
their positions.

## Speed and memory against Go

After changing the lexer, the parser, the printer or the tree, measure
before and after, and against Go:

```sh
cargo run --release -p gomodfile --example bench > /tmp/rust.tsv
(cd crates/gomodfile/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. The small file has 24
requirements and the large one 2,000. The last line is not a time: it is
the bytes of memory that the tree of a file with 200,000 requirements
holds, which Rust reads from the growth of the process and Go from the
growth of its heap after a collection.

Lowest medians of five runs on 2026-12-08, in nanoseconds, with the factor
by which this crate is better than x/mod v0.41.0 on Go 1.27:

| Case | This crate | Go | Factor |
| --- | --- | --- | --- |
| `parse/small` | 7,844 | 36,828 | 4.7 |
| `format/small` | 1,100 | 13,075 | 11.9 |
| `parse/large` | 596,604 | 2,280,991 | 3.8 |
| `format/large` | 76,945 | 968,050 | 12.6 |
| `retained/huge`, bytes | 80,257,024 | 52,634,896 | 0.66 |

The tree holds half as much memory again as Go's: 365 bytes for each line
of the file against 239. Each line has a vector of tokens and up to two
vectors of comments, a vector that holds one element has room for four,
and a position is three words, in every line twice and in every comment.

## What is left out

- `ModulePath`, which the `go` command uses and gopls does not.
- `Comments.After`. Nothing in x/mod or gopls ever fills it, so a node
  has `before` and `suffix` only.
- The edits (`addLine`, `updateLine`, `Cleanup`). gopls makes three of
  them, to drop a requirement, add a replacement and set the requirements.
  The tree is ready for them: a token is a range of one buffer that the
  tree owns, so an edit can append new text to it.
