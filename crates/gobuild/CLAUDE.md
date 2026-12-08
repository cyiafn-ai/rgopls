# crates/gobuild

Which files of a directory are part of a Go package in a given build: a
port of `go/build` of Go 1.27. It is the first layer of package loading,
which rgopls does itself where gopls runs `go list`. A file that is left
out here is a file the editor shows as excluded, so the answers must be
Go's, down to the wording of an error.

The crate answers two questions. `Context::match_file` is Go's
`MatchFile`: is this file part of the build. `Package::import` is Go's
`ImportDir`: what package does this directory hold, with its files on
the lists `go list` prints, its imports, its embed patterns and its
first error. Which module a directory belongs to and what its imports
resolve to are not decided here.

- `Cargo.toml` inherits everything from the workspace. `buildconstraint`
  reads `//go:build` and `// +build` lines, `gosyntax` parses the start
  of a Go file, `gopath` cleans the file names of `//line` directives,
  `gounicode` has Go's white space and its replacing of bytes that are
  not UTF-8. `recorded` is for tests only: it compares with what Go
  answered.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what `MatchFile`
  answers: `main.go` is the program and `seeds.go` the inputs it starts
  from. It is its own Go module. Nothing in the gate builds it.
- `tools/importfixtures/` records what Go makes of a directory, in both
  flavours: `record_test.go` is the recorder, `seeds_test.go` the
  directories it starts from, and `record.sh` runs them.

## Checking against Go

The gate compares with Go's recorded answers for the seeds, without
needing Go. After changing the code, compare on many edited seeds too.

For one file:

```sh
(cd crates/gobuild/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/match.tsv)
GOBUILD_MATCH=/tmp/match.tsv cargo test --release -p gobuild fixtures
```

A record is a build, a file name and a file, and whether `MatchFile`
takes the file, or its error. On 2026-12-08 all 200,000 answers agreed:
54,997 files are part of their build and 8,549 are refused with an
error.

For a directory:

```sh
crates/gobuild/tools/importfixtures/record.sh 200000 /tmp/import.tsv
GOBUILD_IMPORT=/tmp/import.tsv cargo test --release -p gobuild fixtures
crates/gobuild/tools/importfixtures/record.sh tree "$(GOTOOLCHAIN=go1.27.0 go env GOROOT)/src" /tmp/tree.tsv
GOBUILD_TREE=/tmp/tree.tsv cargo test --release -p gobuild recorded_tree
```

The module index can only be called from inside the `go` command, so
the recorder is a test of `cmd/go/internal/modindex`: `record.sh` makes
a copy of the Go tree out of hard links, puts the recorder into it and
runs `go test` there. A record is a flavour, a build, a directory and
its files, and the package Go makes of them, written down by `recDump`.
The second form records every directory under a tree as it is on disk,
and the test reads the same directories. On 2026-12-08 all 200,000
answers for edited seeds agreed, and all 8,214 for the 1,369
directories of the Go 1.27 source tree.

After adding a seed, record the gate's file again, and never edit it:

```sh
(cd crates/gobuild/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
    > ../../src/tests/testdata/match.tsv)
crates/gobuild/tools/importfixtures/record.sh seeds
```

The counts in `src/tests/` then change with them.

The seeds are what the gate holds the code to, so they were tested too,
with one-line breaks of the code, each run against the gate's tests.
Where the first seeds let a break pass, the large file usually had an
input that fails, and the shortest such input is now a seed. To find
the seed for a break that passes, run the large file with
`RECORDED_SHORTEST=<file>` set: `crates/recorded` then keeps the
shortest input that fails.

## Differences from Go

- A file name is text. Go takes any bytes. A name that is not UTF-8
  reaches this crate with U+FFFD for each wrong byte, which is how Go
  itself prints it in the JSON of `go list`, and the recorder writes
  Go's errors the same way.
- `Context` has no file system. `match_file` and `Scanned::scan` are
  given a function that reads the file, so that the caller decides where
  files come from: the disk, or the unsaved text of an editor. The
  caller also words the error for a file that cannot be opened.
- `Package::import` takes files that were read before. The caller lists
  the directory and leaves out directories and links to them.
- A package keeps the first place of each import and embed pattern, not
  every place. `go list` shows no other.
- The flags of `#cgo` lines, the doc comment, `//go:` directives and the
  import comment are not kept. `go list` prints them only when asked, or
  only outside module mode, and gopls does not ask.
- A path is text with `/`. On Windows Go joins with `\`.
- The release tags are a number. Go's context lists `go1.1` to `go1.27`,
  and nothing sets another list.
- The tags a constraint mentions are not collected. Go fills
  `Package.AllTags` with them, which `go list` does not print and gopls
  does not read.
- `UseAllFiles` is left out. Nothing in the `go` command or gopls sets
  it.
