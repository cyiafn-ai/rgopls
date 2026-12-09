# crates/gobuild/src

The work is in two halves. Reading a file is costly and depends on the
file alone, so `scan.rs` does it once and keeps the answer. Judging a
directory for a build is cheap and done in `import.rs` on those answers.
`Context::match_file` does both for one file.

- `lib.rs` names the modules and what the crate gives out.
- `context.rs` is what a build is for, `Context`, and what follows from
  it: which tags hold, which file names are for the build, `match_file`,
  and `match_auto` for the conditions of `#cgo` lines.
- `syslist.rs` is the frozen list of operating systems and architectures
  that a file name can end in.
- `list.rs` is the lists a package keeps its files on (`List`), the kind
  a file name has (`Kind`), and the two keys of a declaration (`Declared`,
  `Part`).
- `read.rs` finds how much of a file Go reads: for a Go file the package
  clause and the imports, for any other source the leading comments. It
  is the byte reader of Go's `read.go`, kept to the letter, because where
  it stops decides which errors a file has.
- `header.rs` finds the constraint lines in what was read and parses them
  with `buildconstraint`: Go's `parseFileHeader` and the reading half of
  `shouldBuild`. `leading` is `parseFileHeader` alone, given out for
  rgopls, which like gopls keeps only the constraint lines of an open
  file. `Unread` and `Unmatched` are the reasons why a file cannot be
  read or judged, with Go's wording.
- `gofile.rs` reads the start of a Go file with the parser: the package
  name, the imports, the `#cgo` lines above `import "C"`, the
  `//go:debug` lines above the package clause, and for a file that
  imports `embed` the patterns of its `//go:embed` lines. It is the
  second half of Go's `readGoInfo`. `Raw` is what the module loader's
  reader makes of the same start, and `Raw::read` is that reader for
  one file whatever its build: Go's `ReadImports` as `ScanFiles` calls
  it.
- `scan.rs` is `Scanned`, everything one file says whatever the build,
  and how an entry that is no regular file is told from a file.
  `Scanned::scan_with_comments` also finds the import comment, for a
  directory outside modules.
- `scandir.rs` is `DirImports::scan`, Go's `ScanDir`: what the module
  loader takes a directory to import, in the same two flavours.
- `cgo.rs` checks `#cgo` lines: Go's `saveCgo`, without the flags.
- `package.rs` is `Package`, what can be wrong with one, `Fault`,
  `DebugLine`, a `//go:debug` line of one of its parts, and Go's
  position of a place in one of its files.
- `importcomment.rs` finds the import comment on the line of the package
  clause (`package p // import "path"`): Go's `findImportComment`, by
  bytes as Go does it.
- `import.rs` is `Package::import`, Go's `ImportDir`, and `Flavour`, the
  choice between the two ways the `go` command has of reading a
  directory. `Reading` adds whether import comments count, which they
  do only outside modules (`Package::import_outside_modules`, Go's
  `ImportComment` mode), and whether every file counts whatever build
  it is for (`Package::import_named`, Go's `UseAllFiles`). The files
  come in the order they are given, which for named files is the
  order of the command line.
- `tests/` compares with Go's recorded answers.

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
- The `//go:debug` lines are found by the third byte of each comment
  above the package clause (`Places::debug_lines` in `gofile.rs`),
  and a comment is read in full only where that byte fits or where Go
  takes carriage returns out of it. Reading each in full was 0.3% of
  a listing of `golist`.
- Nothing in a `Scanned` depends on the build or on the directory. A
  position is kept as the parser has it, with the name of a `//line`
  directive as written. A package keeps that place for each import and
  embed pattern too, and `Package::position` in `package.rs` makes the
  path when an error has to name it: a path for every import was a
  fifth of the work of judging a directory.
- `Package::files` keeps every file once, with its list, in the order of
  the names. Go sorts two of its lists after adding the `.S` files. Here
  that is the same order, because the names come sorted.
- The module loader reads imports with rules of its own, and all of
  them are kept apart from `go/build`'s. Its tags are a set, in
  `Context::loader_tag`: a tag of `-tags` that names a system brings
  the family of that system, and `boringcrypto` is no other name for
  the experiment. Its reader, `imports.ScanDir`, takes every string of
  the import declarations where `go/build` asks the parser, so it finds
  imports in a file the parser refuses. `GoFile::raw` keeps what it
  finds only for a file where the two differ. It refuses a file that
  does not start as a Go file and has a NUL byte later, which
  `go/build` reads whole without looking. And it passes over an entry
  that is no regular file, where `go/build` and the index fail to open
  it: `Unread::Irregular`. The index flavour of `ScanDir` counts every
  file it could not read as a file without imports.
- The import comment is looked for only by `scan_with_comments`. Go
  finds it for every file, and looking cost a listing with modules
  3.4% of its instructions for an answer nobody reads there.
  `Package::import_outside_modules` needs files scanned that way.
- The reader reads one byte more after a `/` that starts no comment,
  before it stops. A NUL byte there is not seen by anyone.
- The two flavours differ in these ways only, each marked in `import.rs`:
  a file that the build leaves out by its name is not looked at by
  `go/build`, while the index marks it invalid when it cannot be read or
  parsed; a wrong `//go:build` line makes one file invalid for
  `go/build` and ends the reading for the index; a source that is not Go
  and cannot be opened, or has a wrong constraint line, is ignored by
  `go/build` and listed by the index; `//go:binary-only-package` counts
  in a file of the package `documentation` only for `go/build`; and an
  error about cgo names the file with its directory for `go/build`, and
  shows a `#cgo` line with its indent.
