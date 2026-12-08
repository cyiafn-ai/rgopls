# crates/gobuild/src

- `lib.rs` names the modules and what the crate gives out.
- `constraint/` is `go/build/constraint`: the expression of a
  `//go:build` or `// +build` line.
- `context.rs` is what a build is for, `Context`, and what follows from
  it: which tags hold, which file names are for the build, and
  `match_file`. `Kind` is what a file extension makes a file.
- `syslist.rs` is the frozen list of operating systems and architectures
  that a file name can end in.
- `read.rs` finds how much of a file Go reads: for a Go file the package
  clause and the imports, for any other source the leading comments. It
  is the byte reader of Go's `read.go`, kept to the letter, because where
  it stops decides which errors a file has.
- `header.rs` finds the constraints in what was read and evaluates them:
  Go's `parseFileHeader` and `shouldBuild`. `Unmatched` is every reason
  why a file cannot be judged.
- `tests.rs` compares with Go's recorded answers.
- `testdata/` holds those answers for the seeds of the recorder.

## Invariants

- `read.rs` and `header.rs` disagree on purpose about what a comment is,
  as Go's two functions do. The reader goes by bytes and knows `/* */`
  anywhere. The header goes by lines: a `//go:build` line counts after
  the first line that is not a comment, a `// +build` line only before
  the last blank line that precedes it.
- A file with a NUL byte before the end of its imports is refused. A Go
  file that does not start like one is read whole and not refused: the
  parser reports it later.
- A `.syso` file is never opened.
