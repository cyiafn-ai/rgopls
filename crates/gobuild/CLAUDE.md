# crates/gobuild

Which files of a directory are part of a Go package in a given build: a
port of `go/build` of Go 1.27. It is the first layer of package loading,
which rgopls does itself where gopls runs `go list`. A file that is left
out here is a file the editor shows as excluded, so the answers must be
Go's, down to the wording of an error.

The crate answers three questions. `Context::match_file` is Go's
`MatchFile`: is this file part of the build. `Package::import` is Go's
`ImportDir`: what package does this directory hold, with its files on
the lists `go list` prints, its imports, its embed patterns and its
first error, and `Package::import_outside_modules` is the same with
import comments, for a directory that no module holds.
`Package::import_named` is the same for Go files named on a command
line, which count whatever build they are for.
`DirImports::scan` is Go's `ScanDir`: what does the module loader of
the `go` command take this directory to import. That is a
third reader with rules of its own, and it runs before the other two:
the packages it finds are the ones an import can resolve to later.
`Raw::read` is that reader for one file, which is how it reads a file
named on a command line.
Which module a directory belongs to and what its imports resolve to are
not decided here.

- `Cargo.toml` inherits everything from the workspace. `buildconstraint`
  reads `//go:build` and `// +build` lines, `gosyntax` parses the start
  of a Go file, `gopath` cleans the file names of `//line` directives,
  `gounicode` has Go's white space and its replacing of bytes that are
  not UTF-8. `recorded` is for tests only: it compares with what Go
  answered. `stopwatch` is for the benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `go/build`. It is
  its own Go module.
- `tools/gofixtures/` is a Go program that records what `MatchFile`
  answers: `main.go` is the program and `seeds.go` the inputs it starts
  from. It is its own Go module. Nothing in the gate builds it.
- `tools/importfixtures/` records what Go makes of a directory, in
  every flavour: `record_test.go` is the recorder, `seeds_test.go` the
  directories it starts from, `scan_seeds_test.go` the directories and
  builds that show the module loader's reader, and `record.sh` runs
  them.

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
its files, and what Go makes of them: the package, written down by
`recDump`, and the imports the module loader finds, by `recScan`. A
count of 200,000 gives a quarter more records, from the directories of
`scan_seeds_test.go`. The second form records every directory under a
tree as it is on disk, and the test reads the same directories.
`RGOPLS_SEED` picks other edits. On 2026-12-08 all 750,000 answers of
three runs agreed, and all 8,214 for the 1,369 directories of the Go
1.27 source tree. Since 2026-12-09 there is a third flavour, `comments`,
which is go/build with import comments, the way the go command reads a
directory outside modules. All 750,006 answers of three runs agreed, a
third of them of that flavour. The gate's file has that flavour only
for the directories where it answers something else than `build`,
because a file a test includes may not pass a megabyte. A second run
has twice found differences that the first had not, so run a new seed
after a change.

The recorder runs as root, which can open every file. What Go does with
a file it may not open is therefore not recorded, and a test in
`src/tests/import.rs` holds it from reading Go.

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

For `Package::import` and what it rests on in `gosyntax` and `gopath`,
359 breaks were tried on 2026-12-08. The gate fails for 358. The last
one cannot be seen: it ends the reading of the imports at a declaration
that is no import declaration, and the parser gives none there. The
first seeds let 68 of them pass, and 82 directories and 3 files were
added for those. Six pieces of code that no break could show were dead
and are gone.

For `DirImports::scan` and what it rests on, 69 breaks were tried the
same day. The gate fails for 67. The other two cannot be seen, because
the reader finds every import the parser finds, in the same order, and
then perhaps more: comparing the two lists by their lengths is the same
as comparing them, and adding the parser's imports to the reader's adds
nothing. The first seeds let one break pass, a NUL byte after the place
where a file stops being Go, and a random directory found a case no
break had asked for: such a file with two `//go:build` lines.

## Benchmark

```sh
G=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)/src
D="$G/net/http $G/runtime $G/..."
cargo run --release -p gobuild --example bench -- $D > /tmp/rust.tsv
(cd crates/gobuild/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . $D > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`crates/stopwatch` says how to read the lines. `$G/...` is the whole
source tree of Go as one case: 1,369 directories and 8,889 source
files. `disk` lists and reads the directories, `memory` has them in
memory, and `judge`, which Go cannot do, makes the packages from files
that were scanned before. `imports` finds what the module loader takes
the directories to import, from the same scanned files.

Lowest medians of ten runs on 2026-12-08, in milliseconds:

| case | here | `go/build` |
| --- | --- | --- |
| `disk/http` | 0.96 | 1.73 |
| `memory/http` | 0.57 | 1.36 |
| `judge/http` | 0.04 | |
| `disk/runtime` | 6.0 | 7.9 |
| `memory/runtime` | 3.3 | 6.3 |
| `judge/runtime` | 0.21 | |
| `disk/src` | 107 | 161 |
| `memory/src` | 51 | 116 |
| `judge/src` | 5.1 | |
| `imports/src` | 2.2 | |

Half of `disk` is reading: the benchmark reads each file whole, 112 MB
for the tree, where Go reads 4 KiB at a time and stops after the
imports. Reading the first 8 KiB of each file instead takes 18 ms less
in a Python loop over the same files. `Scanned::scan` takes the whole
contents, so a caller that reads from disk cannot do that yet.

Counted with `valgrind --tool=callgrind` on a program that scans and
judges the tree once, scanning is 332 million instructions and judging
26 million. Before four changes they were 394 and 96 million: the
reader in `src/read.rs` searches a comment for its end, a character of an
import path is matched and not searched for in a string, the place of
an import is read off its spec, and a declaration keeps its place and
makes Go's position, a path, only when asked.

Keeping what the module loader's reader finds made scanning 337 million
instructions, 1.7% more. The reader keeps the strings of the imports,
and `GoFile::read` checks them against the parser's imports without
unquoting them. Unquoting each, and searching each for a backslash,
cost another 1%.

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
  every place. `go list` shows no other. The place becomes Go's
  position, with the path of the file, in `Package::position`.
- The flags of `#cgo` lines, the doc comment, `//go:` directives and the
  import comment are not kept. `go list` prints them only when asked, or
  only outside module mode, and gopls does not ask. The `//go:debug`
  lines above the package clause are kept, each with its part of the
  package and Go's position, in `Package::debug_lines`: the `go`
  command checks them when it builds the part, and `golist` does the
  same.
- A path is text with `/`. On Windows Go joins with `\`.
- The release tags are a number. Go's context lists `go1.1` to `go1.27`,
  and nothing sets another list.
- The tags a constraint mentions are not collected. Go fills
  `Package.AllTags` with them, which `go list` does not print and gopls
  does not read.
- `UseAllFiles` is there for `go/build` alone (`Reading::all_files`),
  as far as the `go` command uses it: for the Go files of a command
  line. The index never reads that way.
