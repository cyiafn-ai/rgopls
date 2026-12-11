# crates/rgopls/src/load

The packages of a view as gopls gets them: what `packages.Load` of
`golang.org/x/tools/go/packages` gives in the mode gopls loads with.
It runs the `go` command (`goListDriver`, `getSizesForArgs`,
`invokeGo`), reads the packages `go list` prints
(`createDriverResponse`), finds the packages of files
(`runContainsQueries`, `adhocPackage`) and makes the graph of imports
(`refine`).

- `mod.rs` is `Request`, one load, and `list`, which runs the commands
  of a load and returns `Loaded` or the error of `packages.Load`.
- `invoke.rs` is `listed`: a run of the `go` command as an answer, the
  second half of `invokeGo`, which takes many a failure for one.
- `package.rs` is `Package` with its `Problem`s, the `Listed` errors
  of what it depends on and its `Module`: what gopls reads of a
  go/packages `Package`.
- `read.rs` is `Json`: one package as `lsptypes` decodes it, with a
  reader for each field of go/packages' `jsonPackage`, by the number
  of the field.
- `response.rs` is `read`: what one `go list` printed as packages and
  the IDs that were asked for, `createDriverResponse` after the
  command.
- `same.rs` is `alike`: Go's `reflect.DeepEqual` of two packages that
  the command printed under one import path.
- `shown.rs` is Go's `%+v` of a printed package, for the error about
  a package without an import path.
- `roots.rs` is `Roots`: the directories below which an import path
  follows from the place of a package, `determineRootDirs` and
  `getPkgPath`.
- `contains.rs` is `Gathered`, which takes the packages of every `go
  list` of a load and keeps each ID once (`responseDeduper`), `Found`,
  what it comes to, and `Files`, the packages of the files of a query.
- `refine.rs` is `Loaded` with its `Import`s and `refine`: the graph
  of imports.
- `native.rs` is `Native`: what the `go` command of a view builds
  with, asked once (`probe`), and `list`, which has the `golist` crate
  print what `go list` would, where it answers as the command does.
- `overlay.rs` is `Overlaid`: the unsaved texts of a load, written to
  a directory of their own with the file that tells the `go` command
  of them, and removed when the load is over.
- `tests/` runs loads against shell scripts that stand in for the
  `go` command and beside a made-up GOROOT, and reads made-up runs of
  `go list`.
- `replay.rs` gives the loads of `listed.tsv` to `list`, each against
  the shell script of its record, and compares with what go/packages
  made of them. With `RGOPLS_LISTED=FILE` it does the same for the
  loads `record.sh listed` wrote. Its `Stage`, the directory such
  loads run in one after the other, is also what the replay of
  `crate::metadata` loads with. It is for Unix.
- `listed.tsv` is 206 loads with what go/packages' `Load` gave for
  each, written by `record.sh seeds`. A record is the query, the files
  that exist, the files with an unsaved text and the build flags, each
  on a line with unit separators between, then the script, and after
  a tab the answer: `E` and the error, or a line `R` with the IDs that
  were asked for and a line `P` for each package that can be reached
  from them, and after a line `L` what the script was started with.
  A load with two answers has both, with a line `or` between.

## What go/packages does, and this copies

- A load runs two things side by side, unless `golist` answers. One asks `go list -f
  "{{context.GOARCH}} {{context.Compiler}}" -- unsafe` behind the
  build flags, for the sizes of types. The other asks for the release
  tags again, as `crate::gocommand` does, and then `go list -e
  -json=<fields> -compiled=true -test=true -export=false -deps=true
  -find=false -buildvcs=false -pgo=off <build flags> -- <query>`. A
  command before Go 1.19 gets a bare `-json`, one before 1.21 no
  `-pgo=off`.
- The failure to tell the sizes is the error of the load, whatever
  came of the packages. An answer without two words is `could not
  parse GOARCH and Go compiler in format "<GOARCH> <compiler>":` with
  both streams, and a compiler and processor that `gotypes::Sizes`
  does not know is `can't determine type sizes for compiler <%q> on
  GOARCH <%q>`.
- A `go list` that fails is still an answer in many cases
  (`listed`): what a C compiler or `pkg-config` wrote under `# <package>`,
  and for the errors about named files, missing directories and
  directories without Go files a package that go/packages makes up to
  carry the error. `flag provided but not defined` is `unsupported
  version of go`, a command that did not end by itself is `couldn't
  run 'go'`, and everything else is the error text of
  `crate::gocommand`.
- A word of the query is taken apart at its first `=` when what
  stands before it is small letters alone: `file=<path>` asks for the
  package of a file, `pattern=<pattern>` is a pattern like a word
  without `=`, and anything else is `invalid query type "<kind>" in
  query pattern "<word>"`. The patterns are listed first, if there
  are any or the query is empty. Then, for each file, its directory
  is listed, and the file itself if that failed, listed nothing or
  listed one package with one error and no Go files. A Go file that
  the command lists nothing for is a package `command-line-arguments`
  of its own, and one that only has an unsaved text loses the error
  the command gave it. When neither can be listed the error of the
  directory is the error of the load, and when the directory gave
  none the files that follow are not looked at. A package is asked
  for by a file when the command named it for the file and one of
  its Go files has the name of the file.
- A package that is listed by two commands of a load is the one the
  first listed, with the files of the second added to its lists.
- The packages of one command are kept in the order of their IDs. A
  file asks for its packages in that order.
- The build flags stand twice in a command that lists packages, and
  not at all in `go env`.
- What `go list` prints is read one JSON value after the other, into
  go/packages' `jsonPackage` as `lsptypes` knows it (`Go.List`). Text
  that does not fit is `JSON decoding failed: <Go's error>`. A package
  without an import path is the error of the load: its own error, or
  `package missing import path:` with Go's `%+v` of it.
- The ID of a package is its import path, and its package path the ID
  up to the first space. Files are joined to the directory of the
  package. With cgo files the compiler gets the file that stands
  after as many compiled files as the package has Go files, and then
  the Go files. When there is none the package gets the error `go
  list failed to return CompiledGoFiles`. Compiled files that have an
  extension other than `.go` go, `unsafe` has none, and a package
  without any gets its Go files.
- An import is an entry of `ImportMap`, or an ID of `Imports` that no
  entry stands for, under its own name, but for `C`. Under a path
  that both have, the ID itself counts.
- A package that is listed twice: two without an error must be equal
  to `reflect.DeepEqual` (`internal error: go list gives conflicting
  information for package <path>`), one with an error gives way to
  one without, and the later one wins between two with an error. An
  error of the one that gives way that says `not an importable
  package` or `use of internal package ... not allowed` goes to the
  package that imports it, the last on its import stack.
- An absolute import path with an error is a directory without a
  package. It gets the import path that follows from the module or
  the `GOPATH` directory it is in. For that the load asks `go env
  -json GOMOD GOPATH` once, and in a module `go list -m -json all`,
  or without `all` when that fails: the directories of main modules
  and of modules that stand in for others are roots, and of two roots
  the longer one counts.
- The error of a package without Go files may name a file before its
  first colon, in its position or else in its text. If the file is
  there it becomes the file of the package. An error is trimmed, and
  an import cycle gets its import stack.
- The graph is walked from the packages that were asked for. An
  import of a package that is not listed goes, and so does one that
  closes a cycle.
- The texts of open files that are not saved go to every list
  command of the load, also the two that ask for release tags and
  sizes: each is written as `<n>-<name>` into a new directory
  `gocommand-<number>` under `TMPDIR`, or `/tmp`, with a file
  `overlay.json` (`{"replace":{"<path>":"<written file>"}}`) that the
  flag `-overlay=<file>` names after the verb and the build flags.
  The directory goes when the load is over.
- With the setting `verboseOutput` each command is told of twice,
  through `Request::tell`: `starting <command>` and `<duration> for
  <command>`, the command with `GOROOT`, `GOPATH`, `GO111MODULE`,
  `GOPROXY` and `PWD` as it sees them in front.

## Listing without the `go` command

The `golist` crate lists packages as Go 1.27's `go list` does, in
about half the time of the first load. A view asks its command once,
when it first loads (`Native::probe`): `go env -json` for the
variables a listing depends on, and `go list -e -f
{{context.ToolTags}} -- unsafe`, both with `GOTOOLCHAIN=local` and
`GO111MODULE=off`. Nothing is asked unless `GOROOT/VERSION` says
`go1.27.`, so a command that stands in for `go` in a test is never
probed. The view has no `Native` when the command's `GOROOT` is not
the view's, its `GOVERSION` is not Go 1.27, `GOFLAGS` is set,
`GOOS` is `windows`, `GO111MODULE` is not one of the four values Go
knows, or `GOWORK` names a relative path.

- A load with build flags goes to the command, and so does one with an
  unsaved text that is not of a Go file, that is in GOROOT or the
  module cache, whose path is not absolute and clean, or whose
  directory is not on disk. Other texts are read as Go's `fsys` reads
  an overlay: a text stands in for the file or adds it to the
  directory, and a directory with one is fresh, so `golist` reads it
  as `go/build` does and not through the index. The texts are still
  written for the load, because the commands that are told of with
  `verboseOutput` name the file of the overlay.
- `golist` declines whatever it cannot answer as the command would
  (`golist::NeedsGo`), and the load then runs the command.
- A package outside `GOROOT` with files that `cgo` makes goes to the
  command: their names are in the command's build cache.
- `golist::TESTMAIN`, the test program's file, becomes
  `$GOCACHE/testmain.go`, so gopls's `isTestMain` drops the program
  as it drops the command's, whose file is in the build cache.
- Where `golist` listed the packages the release tags and the sizes
  are answered here too, the sizes after the packages. Where it did
  not, both are asked of the command as before: in a module whose
  `go.mod` is broken only the command's failure to tell the sizes
  makes the load fail as go/packages's does.
- With `verboseOutput` an answer of `golist` is told of as a run of
  the command. Its test program's file is named `$GOCACHE/testmain.go`
  where the command's has a hashed name in the build cache: the one
  difference that a comparison of whole sessions on real folders
  found.

## Decisions

- `Loaded` keeps the packages in a vector and the imports of each
  beside it as places in that vector, so the graph has no pointers
  and walking it needs no map.
- A package is read and then let go: for one that is listed again
  only where its text stands is kept, and it is decoded again when
  the two must be compared. That is rare, and a decoded package holds
  about three times what Go's does.
- A load is not cancelled. gopls loads a new view on a context of its
  own, with a limit of ten minutes that is not kept here.
- The server does not read the packages yet: it treats a load that
  was asked for a package and got one as not built. `crate::metadata`
  makes of them what gopls keeps.

## Differences from go/packages

- Go walks the imports of a package in the order of a map, so in a
  cycle of imports with two ways in, the import that goes changes
  from run to run. Here they are walked in the order of their paths.
- go/packages ends the process (`log.Fatalf`) when `go list` prints a
  package directory that is not absolute. Here it is the error of the
  load, with the same text: `internal error: go list returned
  non-absolute Package.Dir: <dir>`.
- In the error for a package without an import path Go prints the
  address of the module of the package, another one in every run.
  Here it is always `0xc000000000`.
- A `null` in the list `DepsErrors` is a nil pointer to Go, which
  gopls dies of when it reads the list. Here it is left out.
- When two runs of `go list` in one load list one package with
  other files, go/packages adds the new files to its lists `GoFiles`
  and `CompiledGoFiles`. Where the `go` command named no file for the
  compiler, the two are one list in memory. With room left behind it,
  as after 3, 5, 6 or 7 Go files, the files added to the second land
  on those added to the first: a Go file of the second run is lost or
  doubled. How much room there is depends on how Go's allocator
  rounds sizes. Here each list gets its own new files. The recorder's random loads
  keep clear of it (`sourceFiles` in `dump/listedrandom.go`); a real
  `go` command gives one package the same files in both runs.
- A package can name an external program for the listing
  (`GOPACKAGESDRIVER`), and a query of more than 16,383 bytes is
  listed in parts. Neither is built.
- Of a module only what gopls reads is kept: path, version, directory,
  `go.mod`, Go version and the module that stands in for it.
