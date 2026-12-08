# crates/gobuild

Which files of a directory are part of a Go package in a given build: a
port of `go/build` and `go/build/constraint` of Go 1.27. It is the first
layer of package loading, which rgopls does itself where gopls runs
`go list`. A file that is left out here is a file the editor shows as
excluded, so the answers must be Go's, down to the wording of an error.

So far the crate judges one file: `Context::match_file` is Go's
`MatchFile`. Reading a whole directory into a package, Go's `ImportDir`,
comes next and builds on the same pieces.

- `Cargo.toml` inherits everything from the workspace. `gounicode` says
  which characters are letters, digits and white space, as Go does.
  `recorded` is for tests only: it compares with what Go answered.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what the two Go
  packages answer: `main.go` is the program and `seeds.go` the inputs it
  starts from. It is its own Go module. Nothing in the gate builds it.

## Checking against Go

The gate compares with Go's recorded answers for the seeds, without
needing Go. After changing the code, compare on many edited seeds too:

```sh
cd crates/gobuild/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . constraint > /tmp/constraint.tsv
GOTOOLCHAIN=go1.27.0 go run . match > /tmp/match.tsv
cd ../../../..
GOBUILD_CONSTRAINT=/tmp/constraint.tsv GOBUILD_MATCH=/tmp/match.tsv \
    cargo test --release -p gobuild fixtures
```

A constraint record is a line and everything `go/build/constraint` says
about it: whether it is a `//go:build` or a `// +build` line, the
expression or the error with its offset, two evaluations, the
`// +build` lines for it and its Go version. A match record is a build,
a file name and a file, and whether `MatchFile` takes the file, or its
error. On 2026-12-08 all 400,000 answers agreed, 200,000 of each kind.
Of the lines, 46,688 are constraints, and of the files, 54,997 are part
of their build and 8,549 are refused with an error.

After adding a seed, record the gate's files again, and never edit them:

```sh
cd crates/gobuild/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . -seeds constraint > ../../src/testdata/constraint.tsv
GOTOOLCHAIN=go1.27.0 go run . -seeds match > ../../src/testdata/match.tsv
```

The counts in `src/tests.rs` then change with them.

The seeds are what the gate holds the code to, so they were tested too:
156 one-line breaks of the code, each run against the gate's tests. The
first seeds let 29 pass. For 23 of them the large files had an input
that fails, and the shortest such input is now a seed, in
`constraintCases` and `matchCases` of `seeds.go`. The rest got a seed
written by hand, or a test in `src/tests.rs`. Now 147 breaks fail the
gate, 8 do not compile, and one changes nothing that can be seen. To
find the seed for a break that passes, run the large files with
`RECORDED_SHORTEST=<file>` set: `crates/recorded` then keeps the
shortest input that fails.

## Differences from Go

- A file name is text. Go takes any bytes. A name that is not UTF-8
  reaches this crate with U+FFFD for each wrong byte, which is how Go
  itself prints it in the JSON of `go list`, and the recorder writes
  Go's errors the same way.
- `Context` has no file system. `match_file` is given a function that
  reads the file, so that the caller decides where files come from: the
  disk, or the unsaved text of an editor.
- The release tags are a number. Go's context lists `go1.1` to `go1.27`,
  and nothing sets another list.
- The tags a constraint mentions are not collected. Go fills
  `Package.AllTags` with them, which `go list` does not print and gopls
  does not read.
- `UseAllFiles` is left out. Nothing in the `go` command or gopls sets
  it.
