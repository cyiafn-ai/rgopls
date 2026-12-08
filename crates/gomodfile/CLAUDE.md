# crates/gomodfile

`go.mod` and `go.work` files as Go reads and prints them: a port of
`golang.org/x/mod/modfile` at v0.41.0, the release gopls v0.24.0 is built
with. gopls parses these files for diagnostics, hover, links, code lenses
and formatting, and its test notes in them are found through the same
parser, so positions, error messages and printed output must be Go's.

The crate reads a file in two steps, as Go does. `parse` is the syntax
half, `read.go` and `print.go`: the tree, with nothing checked.
`File::parse` and `WorkFile::parse` are `rule.go` and `work.go`: they
read the directives off the tree, check them, and rewrite its tokens.
The edits (`AddRequire` and the rest) are not here yet.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes
  and unquotes strings as Go does, `gounicode` says which characters are
  printable or white space, `gosemver` completes a version, `txtar` is
  for tests only: it opens the marker tests, and `stopwatch` is for the
  benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `modfile`. It is its
  own Go module too.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 120,000 texts: the tree, or with `-rules` the directives. It
  is its own Go module, because it imports `golang.org/x/mod`. Nothing in
  the gate builds it.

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

After changing how directives are read, compare those too:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -rules \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modrules.tsv)
GOMODFILE_RULES=/tmp/modrules.tsv cargo test --release -p gomodfile rules
```

Each of these 120,000 texts is read as a `go.mod` file and as a `go.work`
file. On 2026-12-08 every answer agreed: 30,324 sound `go.mod` files and
12,649 sound `go.work` files with every directive, its line and the file
as `format` prints it after the rewrite, and for the rest every error
with its position and both of its texts.

The gate has a small part of this without Go. `src/tests/rules.tsv` holds
Go's answers for the 217 seeds of the recorder. Write it again after
adding a seed, and never edit it:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -rules -seeds \
    > ../../src/tests/rules.tsv)
```

## Speed and memory against Go

After changing the lexer, the parser, the printer or the tree, measure
before and after, and against Go:

```sh
cargo run --release -p gomodfile --example bench > /tmp/rust.tsv
(cd crates/gomodfile/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. The small file has 24
requirements and the large one 2,000. `parse` is the tree alone and
`rules` is `File::parse`, which is the tree and the directives. The last
two lines are not times: they are the bytes of memory that the tree of a
file with 200,000 requirements holds, and that a `File` of it holds. Rust
reads them from the growth of the process and Go from the growth of its
heap after a collection.

Lowest medians of five runs on 2026-12-08, in nanoseconds, with the factor
by which this crate is better than x/mod v0.41.0 on Go 1.27. "Before" is
the first version of each: for the tree, one with a vector of tokens and
two vectors of comments in every line, and for the directives, the port
before it was tuned:

| Case | Before | Now | Go | Factor |
| --- | --- | --- | --- | --- |
| `parse/small` | 7,844 | 4,563 | 26,118 | 5.7 |
| `rules/small` | 13,368 | 7,426 | 44,199 | 6.0 |
| `format/small` | 1,100 | 1,127 | 12,441 | 11.0 |
| `parse/large` | 596,604 | 348,992 | 2,268,272 | 6.5 |
| `rules/large` | 1,065,918 | 579,694 | 2,876,665 | 5.0 |
| `format/large` | 76,945 | 65,114 | 926,789 | 14.2 |
| `retained/huge`, bytes | 80,257,024 | 23,621,632 | 62,654,488 | 2.7 |
| `retained/rules`, bytes | | 31,842,304 | 75,973,816 | 2.4 |

The machine is shared, and a run can be half as fast as the one before
it. The count of instructions does not move: reading the large file 50
times took 600 million before the directives were tuned and 349 million
after, under `valgrind --tool=callgrind`.

The tree holds 107 bytes for each line of that file, against 365 before
and Go's 285. Of the 107, 45 are the copy of the file, 36 the line, 17 its
tokens and 10 its comments. The directives add 37 bytes for each line:
28 for a requirement, 40 for a replacement, and what the allocator keeps.

Go's number for the tree was 52,634,896 until the Go program was fixed:
it let the collector take the text of the file before the second reading
of the heap, which subtracted the text from the tree.

What made the directives fast:

- A token with no quote, bracket or comma is its own value, which one
  pass over its bytes shows. Only other tokens are unquoted and tested
  for quotes character by character.
- A version is read once. Its major version is what is before the first
  dot, because it is already in full, and `+incompatible` is looked for
  as a suffix before the version is read again for its build.
- `// indirect` as the go command writes it is compared whole.
- `gounicode::decode_first` returns an ASCII byte at once, which also
  serves `format`.

Making room for a block's lines ahead of time, and shrinking the lists
at the end, were tried and dropped: neither saved instructions worth
the code, and both raised the memory of the process.

## What is left out

- `ModulePath`, which the `go` command uses and gopls does not.
- `Comments.After`. Nothing in x/mod or gopls ever fills it, so a node
  has `before` and `suffix` only.
- `ParseLax` and version fixers. gopls calls `Parse` and `ParseWork` with
  no fixer, and nothing else.
- `module.CheckPath` and the rest of x/mod's `module` package. `Parse`
  does not check a module path beyond the major version at its end.
- The edits (`addLine`, `updateLine`, `Cleanup`). gopls makes three of
  them, to drop a requirement, add a replacement and set the requirements.
  The tree is ready for them: the text, the tokens and the comments are
  ranges of lists that the tree owns, so an edit can append to a list and
  point a node at the new range. Reading directives already rewrites
  tokens that way.
