# crates/golist

The packages of a Go module and what they import, as `go list` reports
them, found without running the `go` command. gopls learns everything
about a workspace from one call, `go list -e -deps -compiled -test
-json=<fields>`, and waits about a second for it on every change to a
`go.mod` file or a set of imports. rgopls answers the same call itself
where it can answer exactly as the `go` command does, and says why it
cannot where it cannot. An answer that differs from Go's is a package
the editor shows wrong, so the answers are Go's byte for byte, down to
the wording, the position and the import stack of an error.

`list(files, request)` gives a `Listing`: the packages in the order
`go list` prints them, their errors, the main module and what `go list`
writes to its standard error. `Listing::json` is the text of
`go list -json`. `files` is the file system, a `Files`: `Disk` is the
machine's, and a server gives one that answers with the text of the
files an editor has open. For anything not done here `list` gives a
`NeedsGo` that names the reason, and the caller runs the `go` command.
There is no third outcome: no listing is a guess.

- `Cargo.toml` inherits everything from the workspace. `gobuild` reads
  a directory as a package, `gomodfile` parses `go.mod`, `gopath` cleans
  and joins paths, `gosyntax` quotes strings as Go does, `gounicode`
  folds case as Go does, and `json` writes JSON strings as Go does.
  `recorded` and `txtar` are for tests only, `stopwatch` for the
  benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark, which also prints a listing.
- `tools/gofixtures/` is a Go program that records what `go list`
  answers. `main.go` runs the `go` command on each input and writes the
  answer down, `seeds.go` reads the seeds from `seeds.txt`, and
  `mutate.go` makes new inputs by editing the seeds at random. It is
  its own Go module. Nothing in the gate builds it.
- `tools/gobench/` times the `go` command on the case of the benchmark.
  It is its own Go module.
- `tools/std.sh` compares a listing of the real standard library with
  the `go` command's.

## What is done here

One main module that requires no other module, and the standard
library. The patterns are directories and import paths, with or without
`...` below a directory. Cgo packages are listed: the Go files that the
`cgo` tool would write are named `<cgo>` in `CompiledGoFiles`, because
only the tool can make them. `Package::compiled` says so in a type.

The `go` command is needed, and `NeedsGo` says which of these it is, for:

- the tests of the packages (`-test`), which is the next step,
- a `go.mod` with any directive but `module`, `go` and `toolchain`, a
  `go.work` file, a module inside GOROOT, no module at all,
- a `vendor` directory in a module whose go line says 1.14 or later:
  the `go` command builds from it. With an older go line or none the
  directory is like any other, and a missing package is worded
  differently (`Module::build_mod_reason`),
- a `go` or `toolchain` line that makes the `go` command switch
  toolchains or rewrite the file,
- the patterns `all`, `std`, `cmd`, `tool` and `work`, a pattern with
  `...` that is no directory, and a Go file named as a pattern,
- a package that would be built and has a `//go:debug` line or SWIG
  files: the build checks or runs a tool,
- a directory of a package that holds a link, a device or anything
  else that is no file and no directory,
- a file or directory that cannot be read.

Required modules come with the build list: `go.mod` of the
dependencies, the module cache, `go.work` and `vendor/modules.txt`.

## Checking against Go

The gate compares with Go's recorded answers for the seeds, without
needing Go. After changing the code, compare on many edited seeds too:

```sh
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -n 40000 -seed 2 > /tmp/golist.tsv)
GOLIST_FIXTURES=/tmp/golist.tsv cargo test --release -p golist recorded_fixtures
crates/golist/tools/std.sh
```

The recorder runs the real `go list` with the flags gopls passes. A
record is a build, a working directory, patterns and a tree of files,
and what the `go` command printed for them. The standard library of a
record is made up: `src/tests/testdata/goroot.txtar` is written out as
a GOROOT with a `VERSION` file and a link to the tools of the real one.
The `go` command takes it for its own, and a run takes a tenth of a
second, so a record can hold broken packages of the standard library
too. Every run gets an empty build cache, see "Differences from Go".
A seed that this crate leaves to the `go` command says so in
`seeds.txt` with the reason, and the recorder checks that the `go`
command agrees where it refuses the same input.

On 2026-12-08 all 153 seeds, 19,999 edited seeds of the first random
seed and 39,997 of the second agreed byte for byte. `tools/std.sh`
lists a module that imports the whole standard library of Go 1.27 on
the real GOROOT: 332 packages, 311,562 bytes of JSON, equal.

After adding a seed, record the gate's file again, and never edit it:

```sh
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
    > ../../src/tests/testdata/seeds.tsv)
```

The count in `src/tests/mod.rs` then changes with it. To find the seed
for a break of the code that the seeds let pass, run a large file with
`RECORDED_SHORTEST=<file>` set: `crates/recorded` then keeps the
shortest input that fails.

The recorder runs as root, which can read every file. What happens
with a file that cannot be read is therefore tested in
`src/tests/edges.rs` and not recorded. So is whatever else the recorder
cannot set up.

Where this crate leaves an input to the `go` command although the
command answers, the recorder has to know: `usesVendor` in `main.go`
is the rule for a vendor directory. A new reason of that kind needs
its rule there, or every edited seed that meets it counts as a
difference.

## Deliberate breaks

A seed is worth what it catches. On 2026-12-08 a script made 904
one-line breaks of `src/`: an operator swapped, a condition turned, a
call replaced by its opposite, one letter of a text changed. 789
compiled. The 76 seeds of that morning let 245 pass. A seed or a table
row for each rule behind them brought that to 68, and found six
differences from Go that 60,000 edited seeds had not: random edits do
not reach a rule that needs a special name or directory. So read what
passes by rule, and write the seed. Of the 68:

- 34 cannot change a result: a filter that keeps everything, or an
  error passed on that no test provokes.
- 22 change a check that never fails or a value that is the same
  either way: the id of a package that exists, an entry looked up by
  its name from the other end, lengths of texts of the same length,
  an order that does not show.
- 5 need a directory of GOROOT that changed in the last two seconds,
  or a copy of the FIPS module in it (`standard_dir`, `Dir::flavour`,
  `cannot find package "."`). The made-up GOROOT of the records is
  old and has no such copy. This is the part that is not proven.
- 7 are in texts or branches that Go has and nothing reaches in a
  module without requirements: the first walk's words for an import
  with `@`, which the second walk says in its own, `NeedsGo::Internal`,
  a pattern with two wildcards whose first is a directory named with
  `...`, a path in GOROOT with `@`.

Every test that walks or matches runs under `tests::limited`: nine
breaks made a loop endless, and such a break has to fail the test, not
hold the gate.

## Benchmark

```sh
G=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)
cargo run --release -p golist --example bench -- time $G <module> ./...
(cd crates/golist/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . <module> ./...)
```

The case is a module of three files that imports `net/http`: 190
packages of the real GOROOT. On 2026-12-08, lowest median of three
runs of each:

| | this crate | `go list`, caches warm |
| --- | --- | --- |
| time | 48.0 ms | 84.6 ms |
| peak memory | 8.5 MB | 28.8 MB |

This crate starts from nothing each time: it lists every directory and
reads 3,864 files whole. The `go` command reads its index of GOROOT and
its build cache, and without them takes a second. 70% of the time here
is `gobuild` scanning files for their imports, a fifth is the system
reading them. Reading only the head of a file, and keeping what was
scanned between two listings, are the next steps.

## Differences from Go

- The `go` command lists `CompiledGoFiles` of a package that has an
  error when its build cache remembers the same files from a build
  that worked. Its answer therefore depends on what was built before.
  This crate gives the answer of an empty build cache, which is the
  one that does not change: no compiled files for a package with an
  error or one that needs a package with an error.
- The files the `cgo` tool writes are named `<cgo>`. The `go` command
  names them by their place in its build cache.
- `DepsErrors` of one package are in an order of ours. Go sorts them
  by the last import path of each import stack and leaves errors
  with the same one in the order of a map. The recorder sorts both
  sides the same way.
- A path is text with `/`. Windows paths are not done.
- The environment is not read. `Request` and `gobuild::Context` hold
  what GOOS, GOARCH, CGO_ENABLED, `-tags` and GOROOT would say.
  GOFLAGS, GOWORK and GOTOOLCHAIN are taken as not set, so a caller
  whose environment sets them has to run the `go` command.
- The `go` command reads a file in a link that names a directory. Here
  any link in a package directory ends the listing with `NeedsGo`.
