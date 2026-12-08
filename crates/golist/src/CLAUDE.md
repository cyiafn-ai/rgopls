# crates/golist/src

One call, `list`, in the order the `go` command works: find the module,
turn the patterns into packages, walk the imports once to decide what
every path resolves to, walk them again to read each package and find
what is wrong with it, then do what `go list` does with the result.

The request and its answer:

- `lib.rs` names what the crate exports.
- `request.rs` is what a listing is asked for: `Request` and
  `Toolchain`.
- `files.rs` is the file system the loader reads through: the trait
  `Files` with `Folder`, `Entry` and `Kind`.
- `disk.rs` is `Disk`, the file system of the machine.
- `needs.rs` is `NeedsGo`, the reasons to leave a request to the `go`
  command, and `Step`, the result every step of the loader gives.
- `package.rs` is a package as it is listed, `Package`, with its
  errors, and `Loading`, the same package with what only the loader
  needs to know.
- `print.rs` writes a package as `go list -json` does.

The steps:

- `list.rs` is `list` and `Listing`: the packages of the command line,
  what the build of `-compiled` adds, and Go's names for the packages
  that are built for a test.
- `order.rs` is Go's order of the packages, `PackageList`, and the
  flags that the steps over it keep for each package.
- `session.rs` is `Session`, what every step shares: the request, the
  main module and the directories read so far.
- `tree.rs` is `Tree`, the directories read so far. Each is listed once
  and its source files are scanned once.
- `gomod.rs` finds and reads the `go.mod` file, and declines what the
  module asks for that is not done here.
- `roots.rs` turns patterns into packages: Go's `MatchDirs` and its
  resolving of a directory to an import path.
- `resolve.rs` is the first walk, Go's module loader, and `lookup`,
  which the second walk asks what an import resolves to.
- `loader.rs` is `Loader`, what the second walk has so far: packages,
  errors, the stack of imports, and Go's ways of giving a package its
  error.
- `load.rs` is the second walk, Go's `loadImport` and `load`.
- `variants.rs` makes the packages that `-test` adds for a package of
  the command line: Go's `TestPackagesAndErrors`.
- `testfuncs.rs` reads a test file whole and refuses a function that
  has the name of a test and not its signature: Go's `loadTestFuncs`.
- `recompile.rs` is `TestSet`, the packages that test one package, and
  Go's `recompileForTest`: the copies of the packages between the
  program that runs the tests and the tested package, and the import
  cycle that the test files can close.
- `fault.rs` is what is wrong with a package before its imports are
  followed: a path Go refuses at sight, a directory that is no package.
- `checks.rs` is what Go decides from a package alone: the imports it
  adds for cgo, and the file names it refuses.
- `linking.rs` is what the linker adds to the imports of a program.
- `visible.rs` is who may import a package: `internal` and `vendor`.
- `embed.rs` resolves `//go:embed` patterns to files.

Ports of small Go packages that the steps use:

- `glob.rs` is `path.Match` and `filepath.Glob`.
- `gover.rs` is the order of Go versions, `internal/gover`.
- `modpath.rs` is `CheckImportPath` and `CheckFilePath` of
  `golang.org/x/mod`, and the `go` command's checks of a name it would
  hand to a tool.
- `paths.rs` cuts and compares file paths and import paths.
- `pattern.rs` cleans the patterns of a command line and matches `...`.

- `tests/` compares with the `go` command.

## Invariants

- Nothing calls itself once for each level of its input. The second
  walk keeps the packages on the way down in a list (`Frame` in
  `load.rs`), `glob` keeps the names still to match, and the walks over
  directories keep what is still to visit. A Go file can nest imports
  and patterns as deep as it likes, and a server must not run out of
  stack for it. `matches_pieces` in `pattern.rs` is the one exception:
  it calls itself once for each `...` of a pattern, and patterns come
  from the caller, not from files.
- The second walk must stay Go's walk step for step. Which package gets
  an error, which import stack an error shows and which of two errors
  wins all follow from the order in which Go's `loadImport` meets the
  packages. `Loader::stack` is Go's `ImportStack`, pushed and popped at
  the places Go does it. A package whose `deps` are `None` is still
  being loaded, and meeting it again is an import cycle.
- `Session::short_path` and `Loader::set_pos` decide what path an error
  shows. Go shortens a path only if the shorter one names the same
  file, so a path under a file is never shortened.
- An error of `Files` other than "nothing there" ends the listing with
  `NeedsGo::Unreadable`. The loader never guesses what an unreadable
  file holds.
- A directory is read through the reader the `go` command would use:
  `go/build` for a directory with a file that changed in the last two
  seconds, the module index otherwise (`Dir::flavour`). The two differ
  on broken packages.
- Every type has one `impl`, so the steps over `Session` and `Loader`
  that live in other files are functions that take it, not methods.
- A package that is built for a test is a `Loading` of its own, added
  after the ones the walks loaded and never found by its path: an
  import always names the package as it is without the test. It keeps
  the plain import path until the build is done, as in Go.
  `name_for_tests` in `list.rs` then gives it the path with the test
  in brackets.
- Go's build keeps what it learns of a package under a name made from
  its import path, its files and what it imports. Two copies of one
  package for two tests can have the same name. That shows only where
  neither has a Go file: the first is reported for it, the second is
  not. `list.rs` declines such a listing (`NeedsGo::TestCopies`), also
  where Go builds only one of the two, because the recorder cannot
  tell that from Go's answer.
- The tests of one package are made whole before those of the next.
  Go reads the test files and makes the copies of several packages at
  the same time. That shows in nothing it prints: each such step
  changes only the packages of its own test.
