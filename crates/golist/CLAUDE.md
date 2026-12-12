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
`go list` prints them, their errors, the main modules and what `go list`
writes to its standard error. `Listing::json` is the text of
`go list -json`. `files` is the file system, a `Files`: `Disk` is the
machine's, and a server gives one that answers with the text of the
files an editor has open. For anything not done here `list` gives a
`NeedsGo` that names the reason, and the caller runs the `go` command.
There is no third outcome: no listing is a guess.

- `Cargo.toml` inherits everything from the workspace. `gobuild` reads
  a directory as a package, `gomodfile` parses `go.mod`, `gopath` cleans
  and joins paths, `gosemver` orders the versions of modules, `gover`
  orders Go versions and reads the go line of a `go.mod` file,
  `gosyntax` quotes strings as Go does, `gounicode` folds case as Go
  does, `json` reads and writes JSON as Go does, and `sha256` with
  `hexcode` makes the hash of a `go.mod` file that `go.sum` holds.
  `recorded` and `txtar` are for tests only, `stopwatch` for the
  benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark, which also prints a listing.
- `tools/gofixtures/` is a Go program that records what `go list`
  answers. `main.go` runs the `go` command on each input and writes the
  answer down, `seeds.go` reads the seeds from `seeds.txt`, for the ones
  without modules `outside.txt`, for the ones with a `go.work` file
  `work.txt`, for the ones that name Go files `files.txt` and for the
  ones with `godebug` and `//go:debug` lines `godebug.txt`, for the ones
  with `replace` lines `replace.txt`, for the ones with requirements
  under a go line older than 1.17 `unpruned.txt`, for the ones with
  `retract`, `tool` and `ignore` lines `lines.txt`, for the ones with
  `exclude` lines `exclude.txt`, for the ones for the `go.mod` file
  of a dependency `depmod.txt`, for the ones with a vendor
  directory `vendor.txt` and for the ones with packages in GOPATH
  `gopath.txt`. `modcache.go` adds to a seed what a
  download leaves in the module cache and the lines of `go.sum`,
  `mutate.go` makes new inputs by editing the seeds at random,
  `mutatemod.go` has the edits of `go.mod`, `go.sum` and the module
  cache, `mutatework.go` the edits of a workspace, `mutatereplace.go`
  the edits of `replace` lines, `mutatevendor.go` the edits of a
  vendor directory and its `modules.txt`, `mutategopath.go` the edits
  of the directories of GOPATH, `replace.go` knows where this crate
  leaves `replace` lines to the `go` command, `gopath.go` knows where
  this crate leaves a listing without modules to the `go` command, `work.go` where it
  leaves a workspace to it, `named.go` what the `go` command makes
  of Go files on its command line, and `godebugs.go` records what the
  `go` command says of each GODEBUG setting of its own table. It is
  its own Go module. Nothing in the
  gate builds it.
- `tools/gobench/` times the `go` command on the case of the benchmark.
  It is its own Go module.
- `tools/module.sh` compares a listing of a module on this machine
  with the `go` command's, on the real GOROOT and module cache, and
  says why this crate leaves a module to the `go` command.
- `tools/survey.sh` fetches well-known modules from the Go module
  proxy and hands each to `module.sh`, see "Real modules".
  `tools/survey.txt` is its list of modules.
- `tools/std.sh` makes a module that imports the real standard library
  and hands it to `module.sh`.
- `tools/markerloads/` stands in for the `go` command while gopls runs
  the marker tests and counts the loads this crate answers, see "The
  loads of gopls". It is its own Go module.

## What is done here

One main module or the modules of a workspace, with the modules they
require, and the standard library. The
patterns are directories and import paths, with or without `...`
below a directory. A directory of the module cache is a pattern too:
gopls asks that way for the package of a file of a dependency. Go
files in place of patterns make one package, see below.

A required module is read from the module cache
(`Request::module_cache`), and only from there. The lookup of an
import is Go's: the main module and the modules that `go.mod` names
are asked first, and the graph of all `go.mod` files is read only when
none of them has the package. A main module whose go line is older
than 1.17 has other rules, see "A main module older than Go 1.17".
Every file is checked against `go.sum`
as the `go` command checks it. After the walk comes the question
whether the `go` command would want `go.mod` changed, which it refuses
to do for `go list`. `Listing::required` has what `go list` prints of
each module, and `Package::module` (`Owner`) says which one a package
is in. Cgo packages are listed: the Go files that the
`cgo` tool would write are named `<cgo>` in `CompiledGoFiles`, because
only the tool can make them. `Package::compiled` says so in a type.

Without a module the `go` command works as it did before modules,
which it calls GOPATH mode: where GO111MODULE is `off`, or `auto` and
no `go.mod` or `go.work` file is above the working directory
(`Request::modules`, a `ModuleMode`). gopls loads every folder without
a `go.mod` file that way, with the patterns `./` and `builtin`.
`Listing::modules` is empty then. A directory is a package named
after its path, `_/home/me/dir`, every other import is looked for in
GOROOT, and the directories are read with their import comments
(`package p // import "path"`). Done here: a directory outside GOROOT
and GOPATH and import paths of GOROOT as patterns, imports by a
relative path, the `vendor` directories of GOROOT, the errors for a
package that is nowhere, an absolute import, an import path that is
not clean and an import comment that names another path, and all of
`-test`. `Request::gopath` has the entries of GOPATH. Their `src`
directories are searched after GOROOT's, so a package of GOPATH is
listed too, with the `vendor` directories above its importer, and so
are the patterns that name packages: an import path, a pattern with
`...` over directories (`./...`) or over import paths (`x/...`,
`...`), and `all`, `std`, `cmd`, `tool` and `work`. See "GOPATH".

A workspace is a `go.work` file and the modules it names with `use`,
which are all main modules. `Request::work`, a `WorkFile`, is GOWORK:
the nearest `go.work` file at or above the working directory, none,
or one file. gopls sets `GOWORK=off` for some loads. `Listing::modules`
has the modules in the order of the file, and `Owner::Main` holds the
place of a package's module among them. Done here: a `go.work` file
with a `go` line and `use` lines, written one by one or in a block,
with relative or absolute directories. A package of one module may
import a package of another without a line that says so. A directory resolves to a package of the first
module that has it, a pattern with `...` has to start in one of the
modules and passes over a module nested in the one it walks, and the
errors are the ones only a workspace has: a directory in a module
that `go.work` does not name, an import found in two modules, and a
package that no module has, for which the `go` command says in which
module's directory to run `go get`. The `toolchain` line of a module
is passed over in a workspace, and a module without a go line is
printed without a Go version.

The modules of a workspace may require modules. The rules are not
those of one main module, see "A workspace with requirements". In
short: an import is looked for in the main modules alone before the
graph is read, a hash may stand in `go.work.sum` or in the `go.sum`
file of any module of the workspace, no `go.mod` file is ever said to
need a change, and the `go` command reads the `go.mod` file of every
module of the graph for each listing with a package outside the
standard library. So a workspace is answered where every such file
is in the module cache with a hash, and declined as a download or a
missing hash where one is not.

`Request::proxy`, a `Proxy`, says where the `go` command would ask
for a module that the module cache does not have: servers, nowhere
(`GOPROXY=off`), or one directory (`GOPROXY=file:///dir`). It is read
for a workspace alone. Where nothing can have the `go.mod` file of a
required module, the `go` command goes on without it, and so does
this crate, see "Where no server can be asked". gopls's marker tests
make such workspaces: modules that require each other at a version
nobody published.

A `replace` line of a main module that puts a directory in the place
of a module is done here, for one main module and for the modules of
a workspace, for every version of the module or for one, see
"Replace lines". The directory is read as the module: its `go.mod`
file is the module's, with any module path or none and without a
hash, and its packages are the module's packages. `go list` prints
such a module with its required version and a `Replace` object
(`Required::replace`, a `Replaced`), and with the directory, `go.mod`
file and Go version of the replacement. `Module::replaces` has the
lines of a main module. This is how a repository with several
modules is built without a `go.work` file, and how a fork on disk
takes the place of a dependency.

Go files as the arguments, `go list a.go b.go`, make one package
named `command-line-arguments` (`COMMAND_LINE`) out of exactly those
files, whatever their names and build constraints say. gopls asks
that way for a file that no package of its workspace has. The
arguments are Go files when one of them ends in `.go` and is a file,
and then all of them have to be files of one directory, written with
the same directory. With modules the roots of the first walk are
what the files and the test files among them import, and the tests
of those roots are not walked, with `-test` or without. The
package is in no module, and for the rules of `internal` directories
it stands where its directory stands in the main modules. With
`-test` its test files make the three test packages. An argument
that does not end in `.go` among Go files is answered as the `go`
command answers it, with one package that has an error and nothing
else, before any `go.mod` file is read.

The `retract`, `tool` and `ignore` lines of a main module are done
here, for one main module and for the modules of a workspace, see
"Retract, tool and ignore lines". A `retract` line changes no
listing, but the `go` command holds its versions to the module path
when it reads the file. A `tool` line names a package that the
pattern `all` counts in, which matters where `go.mod` is checked
after the walk. An `ignore` line keeps directories out of a pattern
with `...` (`Module::ignores`, an `Ignores`, and `Module::tools`).

The `exclude` lines of a main module are done here too, see "Exclude
lines". No `go.mod` file of the build requires a version that such a
line names (`Module::excludes`).

The `godebug` lines of `go.mod` and `go.work` and the `//go:debug`
lines of Go files are checked as the `go` command of Go 1.27 checks
them, with its table of settings. A line that is fine changes nothing
gopls asks for. A wrong line of the `go.mod` file of the main module
stops the `go` command (`NeedsGo::Stops`), and so does one of
`go.work` (`NeedsGo::WorkStops`). In a workspace the lines of the
modules are passed over, as are those of a required module always. A
wrong `//go:debug` line above the package clause is the error of the
package that is built from the file, in Go's words: `# <package>`,
then a line for each wrong setting and two for each setting that is
there twice, with the file as seen from the working directory.
Whatever needs the package then has a dependency error. With `-test`
the lines of the test files are those of the package with its tests,
and the lines of the external test files those of their package.

With `Request::tests`, the flag `-test`, every package of the command
line that has test files is listed with the packages that test it: the
package with its test files (`p [p.test]`), the package of its external
tests (`p_test [p.test]`), the program that runs both (`p.test`), and a
copy of every package between that program and the tested package,
which imports the package with the test files. `Package::for_test`
names the tested package. The one Go file of the program is written by
the `go` command into its build cache. Here it is named `<testmain>`
(`TESTMAIN`), and a caller that needs a path puts one in its place.
gopls drops such a program when its file is in the build cache.

The `go` command is needed, and `NeedsGo` says which of these it is, for:

- a `go.mod` with an `exclude` or `retract` line whose version is not
  written in full, which the `go` command asks a server about
  (`NeedsGo::Directive("exclude")`, `NeedsGo::Directive("retract")`),
  a `replace` line that is not
  done here (`NeedsGo::Directive("replace")`, `NeedsGo::Replacement`,
  see "Replace lines"), a module inside GOROOT or inside the module cache, no
  module where GO111MODULE is `on` or not set, and a `go.mod` file
  directly in `/tmp`, which the `go` command passes over when that is
  its directory for temporary files,
- a workspace that stops the `go` command (`NeedsGo::WorkStops`): a
  `go.work` file that is not there or does not parse or is for a newer
  Go than the toolchain, a module without a `go.mod` file or with one
  that does not parse or has no module path or a path the `go` command
  refuses, a module for a newer Go than `go.work` is for, where the
  module is for 1.21 or later and a `go.work` file without a go line
  counts as 1.18, a directory or a module path twice, and `replace`
  lines of the modules that the `go` command cannot take together. It
  is one reason and it comes before the others, see the recorder's
  rules,
- a `go.work` file with a `replace` line that a module's line would
  leave to the `go` command (see "Replace lines"), or with a `use`
  directory written as an absolute path that is not clean
  (`NeedsGo::WorkDirective`), and one that names no module,
- a workspace with a requirement whose `go.mod` file, or one below it
  in the graph, is not in the module cache (`NeedsGo::Download`) or
  has a hash in no file (`NeedsGo::Sums`). The `go` command asks a
  server for the first, and for the second it asks the checksum
  database or takes the file as it is, and writes `go.work.sum`.
  Where `Request::proxy` says that nothing can have the file, the
  first is declined only for an import that needs the graph, see
  "Where no server can be asked",
- without modules: a directory below a `src` directory of GOROOT or
  GOPATH that has no import path there and is named by a relative
  path, as a pattern or an import (`NeedsGo::InGopath`: the `src`
  directory itself, a directory below `testdata`, and one that GOROOT
  or an earlier entry has under the same path), an entry of GOPATH
  that is relative, is GOROOT or has its `src` directory inside
  another's (`NeedsGo::GopathEntry`), a link that a pattern with
  `...` over import paths may match (`NeedsGo::Irregular`), the
  pattern `cmd` in a GOROOT without `src/cmd` (`NeedsGo::Pattern`),
  and a path whose first element is `vendor` that GOROOT and GOPATH
  both have
  (`NeedsGo::VendorTwice`),
- without modules, what the `go` command answers in one of two ways
  or not at all, see "Races and a crash of the `go` command":
  `NeedsGo::Lost`, `NeedsGo::ImportComment`, `NeedsGo::VendorTwice`,
  `NeedsGo::ReadAhead` and `NeedsGo::EndlessBuild`,
- anything that stops the `go` command once it has read `go.mod`
  (`NeedsGo::Stops`): a package from a module that `go.mod` does not
  name, a requirement that another `go.mod` file raises, a hash that
  is not the one of `go.sum`, a `go.sum` line that is no line, a
  dependency written for a newer Go, a `tool` line for what is no
  import path. The `go` command checks several
  of these at once, so they are one reason. Under a go line older
  than 1.17 it is also any `go.mod` file below the required modules
  that is not in the module cache or has no hash, needed or not,
- a module, or one of its files, that is not in the module cache
  (`NeedsGo::Download`): the `go` command downloads it. This holds
  even where the listing would not show the module, because what the
  download brings can change the answer. It also holds for the `.info`
  file of every module that the walk found a package in, listed or
  not, see "The read-ahead of the `go` command",
- a package that the listing shows and whose module has no line in
  `go.sum` (`NeedsGo::Sums`). The `go` command answers with an error
  of the package,
- a requirement that is not written as the `go` command writes it, a
  `.info` file of the cache that the `go` command did not write, and
  a `go.mod` file of a dependency that the `go` command refuses or
  that declares another module (`NeedsGo::DependencyGoMod`), see "The
  go.mod file of a dependency",
- a `vendor` directory that the `go` command builds from, where that
  is not a main module alone with a go line from 1.17 on or a
  workspace: a module whose go line says 1.14, 1.15 or 1.16. See
  "Vendor directories" for the rest,
- where GOTOOLCHAIN lets the `go` command switch
  (`Toolchain::switches`), a `go` or `toolchain` line of the `go.work`
  or `go.mod` file it works with that names a newer Go, and a
  `toolchain` line that names no Go, which stops it before it parses
  the file: Go's `toolchain.Select`, `gomod::select`, which finds the
  lines as Go's `GoModLookup` does, without parsing. With `local` the
  `go` command passes over the `toolchain` line of either file. A go
  line of `go.mod` for a newer Go is left to the `go` command either
  way, and so is a `toolchain` line that makes it rewrite the file,
- the patterns `all`, `std`, `cmd`, `tool` and `work`, and a pattern
  with `...` that is no directory,
- Go files on the command line that stop the `go` command
  (`NeedsGo::FilesStop`): a file that is not there or is a directory,
  files of two directories, a NUL byte where the module loader reads
  the imports, and no file left once the files that import `C`
  without cgo are set aside. Go files in a directory of GOROOT or
  GOPATH (`NeedsGo::InGopath`, with modules too): while the `go`
  command loads them the package has the import path of the
  directory. And a file that imports `command-line-arguments`
  (`NeedsGo::Pattern`), which is another package of that name,
- a package that would be built and has SWIG files: the build runs a
  tool,
- with a toolchain that is not Go 1.27, a `godebug` line of `go.mod`
  (`NeedsGo::Directive`) or `go.work` (`NeedsGo::WorkDirective`) and
  a `//go:debug` line of a package that would be built
  (`NeedsGo::GoDebug`), in a test file too with `-test`: the settings
  are a table of the toolchain, and the one here is Go 1.27's,
- two copies of one package for tests where neither has a Go file, as
  for a directory with nothing but external tests of a program that
  another tested package imports. The `go` command builds both under
  one name in its build cache, says of the first that it has no Go
  files and takes the second from the cache without a word. Which is
  first follows from the order of its build,
- a package in an import cycle that has external tests alone and is
  built for the test of another package too (`NeedsGo::TestCycle`).
  The `go` command prepares the tests of the packages in goroutines.
  One gives the package the error `import cycle not allowed in test`
  while the other copies the package, so the copy has that error or
  the one from before, 19 against 21 of 40 runs on 2026-12-09,
- a directory of a package that holds a link, a device or anything
  else that is no file and no directory,
- a file or directory that cannot be read.

### A workspace with requirements

What Go 1.27 does where a module of a workspace has a `require` line,
found in its source and by hand, and held by the seeds of `work.txt`:

- An import is looked for in the main modules first, and in nothing
  else. Only an import that none of them has makes the `go` command
  read the graph and ask the versions it selects (`src/locate.rs`). A
  package found in a main module is never ambiguous with one of a
  required module. A main module wins over a required version of its
  own path, whose `go.mod` file still counts in the graph.
- The graph starts at every main module. What a main module requires
  is read as far as its own go line says: its file alone from go
  1.17, every file below before that or without a go line. Then comes
  a second reading that only a workspace has: where the build takes a
  higher version of a module than a main module requires, that
  version is read with the modules it names, and the same below it,
  until nothing new is taken (`Reading::reload` in `src/modgraph.rs`).
- Once the packages are found, the `go` command reads the whole graph
  for the hashes it keeps, for every listing that has a package in a
  module or a package with an error outside the standard library
  (`check_workspace` in `src/tidy.rs`). A listing of packages of the
  standard library alone does not read it.
- A file of the module cache is looked for first and its hash second.
  In `go.work.sum` the first `h1:` line of a module decides. Where
  `go.work.sum` has none, every `h1:` line of the `go.sum` files of
  the modules must be the hash, and one other line stops the `go`
  command. A listing shows a hash only where all files agree
  (`src/sums.rs`). All the files are read when a hash is first asked
  for, and a line that is no line in any of them stops.
- A module is direct where a line of any main module requires it
  without `// indirect`, or a package of a main module imports from
  it, in a test file too. With one main module an `// indirect` line
  keeps the module indirect whatever imports it.
- A package of a main module that imports, in a file that is no test
  file, from a module whose `go.mod` file the graph did not read gets
  the error `imports <path> from implicitly required module; to add
  missing requirements, run: go get <module>@<version>`. That is a
  module which only a required module names. The last such import in
  sorted order is the one named. The package keeps its directory, so
  an error of its own files wins.
- A `go.mod` file of a dependency for a newer Go stops the `go`
  command only where an import makes it read the graph.

### Where no server can be asked

What Go 1.27 does in a workspace where the `go.mod` file of a required
module is not in the module cache and no proxy has it, found by hand
and held by seeds 132 to 150 of `work.txt`:

- The `go` command asks for one file, `<module>/@v/<version>.mod`,
  and for nothing else. With `GOPROXY=off` it asks nobody, with a
  `file://` directory it looks into the directory. It asks before it
  looks for a hash, so a missing hash does not matter then.
- A graph that could not be read whole is no failure by itself. The
  reading for the hashes drops the error, so a listing in which every
  import is found in a main module or in the standard library is the
  one of a workspace without that requirement: exit 0, no error,
  nothing written. The module below the missing file is not read, and
  the rest of the graph is.
- An import that needs the graph gets the first error of the graph as
  its own, in Go's words `<module>@<version>: module lookup disabled
  by GOPROXY=off` or `reading file:///...mod: no such file or
  directory`. This crate renders neither and says
  `NeedsGo::Download`, where the listing would show the error. It
  does not always: the module loader asks for every import of a
  package, and the listing stops short of the imports of a package
  with a file name that the `go` command refuses, or leaves out a
  file that does not parse. So the trouble is kept with the import
  (`Refusal::Unreachable` in `src/resolve.rs`) and declines when the
  second walk asks for the package (`src/read.rs`), as a missing line
  of `go.sum` does.
- The first error is found from the main modules sorted by path, one
  level after the other, and the `require` lines of a module of a
  workspace count in the order of its file, not sorted
  (`Root::place` in `src/gomod.rs`, `Start::of` in
  `src/modgraph.rs`). That order decides between a file for a newer
  Go, which stops the `go` command, and a missing one, which is the
  error of a package.
- A `go.mod` file of the cache that starts with `//vgo 0.0.` counts
  as missing, the `go` command asks for it again.
- GONOPROXY and GOPRIVATE make the `go` command ask the module's own
  server whatever GOPROXY says. A caller passes `Proxy::Servers`
  where either is set, or where GOPROXY is anything but `off` or one
  `file://` URL of a clean absolute path.

So `in_cache` of `src/summary.rs` answers `Trouble::Unreachable` in
place of `Trouble::Download` for such a file: the graph does not
count it as a download, `check_workspace` goes on, and only an
import that needs the graph and that the listing follows declines. With a directory as the proxy
the file has to be plainly absent from it. A proxy directory that has
the file is a download, which the `go` command would copy into the
cache. One main module keeps its declines: there the `go` command
wants every file, and its errors are not built.

### Replace lines

What Go 1.27 does with a `replace` line whose right side is a
directory, found in its source and by hand, and held by the seeds of
`replace.txt`:

- A line names a module at one version or at every version. A line
  for the version wins over a line for all (`Replacements::of`). The
  main module itself is never replaced. A relative directory is seen
  from the directory of the `go.mod` file. Lines in the `go.mod` file
  of a replacement or of any other module that is no main module
  count for nothing.
- The directory stands for the module everywhere: where the module
  cache is asked for a directory or a `go.mod` file (`fetch` and
  `summary` in `src/modules.rs`), and where a directory is a pattern
  (`path_in_cache` in `src/roots.rs`). No hash is asked for, and
  nothing is asked of a server or of an `.info` file. The `go.mod`
  file of the directory may declare any module path or none.
- `go list` prints the module with the version that is required,
  then `Replace` with `Path`, `Dir`, `GoMod` and `GoVersion`, and no
  `Time`, `Sum` or `GoModSum`. `Dir`, `GoMod` and `GoVersion` of the
  module are those of the replacement. `Replace.Path` is the
  directory as the line spells it, `./../r/.` too. In a workspace it
  is the directory as seen from `go.work`, with `./` in front where
  it does not start with a dot, and an absolute one stays as written.
- An import that no module of the build has is looked for in the
  directories of `replace` lines whose module path starts the import
  (Go's `queryImport`, `in_replacement` in `src/locate.rs`). Each
  such module counts at the highest version it has a line for, and a
  module with lines for all versions alone at the lowest version of
  its major version, `v0.0.0-00010101000000-000000000000`. A module
  that the build has at that version or a higher one is passed over.
  The longest module path with the package is named: `module X
  provides package P and is replaced but not required; to add it:`,
  then `go get X`, with `@version` for a line of one version. Where
  none has the package and the import path is one that no server
  could have, such as `local/x/nosuch`, the error is `module
  local/x@latest found (v0.0.0-00010101000000-000000000000, replaced
  by ../r), but does not contain package local/x/nosuch`. Otherwise
  the usual error for a missing package stands.
- A required module with a path that the module cache has no place
  for, such as `local/x`, is fine where a line replaces it
  (`unplaced` in `src/gomod.rs`).
- In a workspace each module is asked for a line of the version,
  then for a line of all versions, and the last module with a line
  wins (Go's `replacementFrom`, `winner` in `src/replace.rs`). A
  module of the workspace that a line replaces by its own directory,
  the shape of a repository with several modules, stays a main
  module: the line counts for the version another module requires,
  whose `go.mod` file is then the directory's.
- A `go.mod` file of a replacement for a newer Go stops the `go`
  command where it reads the file, as one of the module cache does.
- A right side with a version names that version of a module of the
  module cache, the same module or another one (Go's
  `resolveReplacement`). The `go` command reads it as it reads any
  module of the cache: the hashes of `go.sum` are those of the
  replacement, and so are the directory, the `go.mod` file and the Go
  version of the module. That file must declare the path of the
  replaced module or of the replacement. `go list` prints the
  module with the version that is required and no `Time` or hashes,
  then `Replace` with the replacement's `Path`, `Version`, `Time`,
  `Dir`, `GoMod`, `GoVersion`, `Sum` and `GoModSum`. A module that
  is replaced but not required is fetched before it is searched for
  an import, so a missing hash or download is the answer there. Where
  no module could have an import path, the error names the
  replacement as `path@version`.
- One version of the module cache that stands for two module paths
  in the build, such as the replacement of one module and a
  requirement of another, stops the `go` command when it has loaded
  the packages (Go's `checkMultiplePaths`, `used_twice` in
  `src/tidy.rs`, `NeedsGo::Stops` or `WorkStops`). It looks at the
  build list where the walk or the check of `go.mod` read the graph,
  and else at the roots: the requirements of a main module that is
  alone, or in a workspace the main modules, which never clash. The
  graph that the `go` command reads afterwards for the hashes it keeps
  comes too late to count.
- In a workspace a module of the graph for a newer Go stops the `go`
  command as it loads the packages, before it looks for one version
  that stands for two paths (`NeedsGo::Stops`), but only where the
  walk found a package and so asks the graph again: a pattern that
  matches nothing reads the graph without a word about it, and the
  two paths are then the reason (`check_workspace` in `src/tidy.rs`).
  A `go.mod` file of the graph without a hash hides what is behind
  it, so that is left to the `go` command (`NeedsGo::Sums`); the
  recorder takes that answer wherever the `go` command stops after a
  missing hash (`lacksSum`).
- A replaced module's `GoVersion` is the go line kept for its own
  version where another module is replaced by exactly that version,
  and else the replacement's: Go's `rawGoVersion` is keyed by module
  version (`kept_go_version` in `src/modules.rs`).

Left to the `go` command, all decided when `go.mod` is read, from its
text and from what is at the directory. The `go` command meets some
of these only later, or only for some listings, and all such
listings are left to it:

- a version on either side that is not written in full or is
  spelled another way, such as one of `gopkg.in` in the old form, a
  line for or to the module `go` or `toolchain`, and an absolute
  directory that is not clean, which the `go` command has two names
  for (`NeedsGo::Directive("replace")`),
- a replacement version whose `go.mod` file declares another module
  path, for which the `go` command gives every package that needs the
  module an error (`NeedsGo::DependencyGoMod`),
- a right side that is no directory (`NeedsGo::Replacement` with the
  directory): an import under the module path makes the `go` command
  say `replacement directory ../r does not exist`, required or not,
- where a main module, in a workspace any of them, has a `require`
  line: a directory without a `go.mod` file that is a file, and a
  replacement `go.mod` file that does not read as the file of a
  dependency, see "The go.mod file of a dependency"
  (`NeedsGo::Replacement` with the first such directory,
  `Lines::unread`). The `go` command gives every package that needs
  the module an error, if it reads the file at all. So
  every such file is read once when the line is read, needed or not.
  Without a `require` line no module is in the graph, the `go`
  command reads no `go.mod` file of a replacement, and the listing
  is answered: gopls's own test data replaces a module that nothing
  requires by a directory of packages,
- two lines of one file for one module, or one version of it, that
  name two directories, over which the `go` command stops when it has
  read the file, before it looks at the module path (`NeedsGo::Stops`,
  in a workspace `NeedsGo::WorkStops`),
- one directory in the place of two modules, over which the `go`
  command stops when it has loaded the packages and chose both (the
  same two reasons),
- in a workspace, two modules with a line for one module, or one
  version of it, that name two directories, over which the `go`
  command stops at once, and a line for a version in a module after
  another module's line for that version or for all that is spelled
  another way, over which it stops when it looks the module up
  (`NeedsGo::WorkStops`),
- in `go.work`, a line for every version of a main module, which
  the `go` command reports as `workspace module M is replaced at all
  versions in the go.work file` and stops over, and two lines for one
  module that name two directories (`NeedsGo::WorkStops`). Its other
  lines follow the rules of a module's lines, a directory relative to
  `go.work`, and a line Go first asks a server about is
  `NeedsGo::WorkDirective("replace")`.

The lines of `go.work` (`Replacements::new` with `of_work`, Go's
`replacementFrom` and `makeMainModules`):

- A line of `go.work` comes first: for its version, or for every
  version where it names none, no module's line counts. A module's
  line for another version still does.
- Its directory shows as the line spells it (`Replacement::as_written`),
  where a module's line shows relative to `go.work`.
- Two modules whose lines for a module that `go.work` replaces name
  two directories do not stop the `go` command.
- Go's `highestReplaced`, the version at which a module that is not
  required is looked for an import, passes over the lines of the
  modules for a module that `go.work` has a line for.
- The check of `vendor/modules.txt` takes the lines of `go.work` too
  (`Replacements::of_work`), and one directory in the place of two
  modules counts across `go.work` and the modules (`shares`).
- A `go.work` file that uses no module makes the `go` command make up
  one for the command line: it then reads neither the `replace` lines
  of `go.work` nor the vendor directory, so `WorkWithoutModules` comes
  before both.

Four more rules of the `go` command came out of the random edits of
`replace` lines and are older than they are:

- A main module that requires its own path is fine, but one that
  requires it at two versions has a `go.mod` file the `go` command
  wants changed, since it writes one line for a path
  (`requires_itself_twice` in `src/tidy.rs`).
- Where the `go.mod` file of a module that a package came from
  requires the main module itself, the spot check of the `go` command
  fails: it holds the requirement against no version. It then reads
  the graph, which takes the main module as it is, so nothing is
  wrong unless a file of the graph is missing or has no hash, which
  stops it (`Spot::NamesMain` in `src/modules.rs`, `spot_checked` in
  `src/tidy.rs`). Two modules that require each other are common.
- A module path has no element that starts with a dot (Go's
  `module.CheckPath`), though an import path may. So
  `example.com/y/.d/p` is a path that no server could have
  (`is_module_path` in `src/modpath.rs`).
- A wrong `godebug` line of `go.mod` stops the `go` command before it
  looks at the module path, as two `replace` lines that clash do. So
  a module path it would refuse is the reason only where neither is
  there (`stops_first` in `read` of `src/gomod.rs`).

### Retract, tool and ignore lines

What Go 1.27 does with these lines of the `go.mod` file of a main
module, found in its source and by hand, and held by the seeds of
`lines.txt`. In the `go.mod` file of any other module they count for
nothing.

- A `retract` line is for those who require the module and changes
  no listing. But the `go` command reads the file of a main module
  with a version fixer (`fixVersion` in `cmd/go/internal/modload`),
  and Go's `fixRetract` then holds every `retract` line to the module
  path: without a `module` line the file does not parse, `no module
  directive found, so retract cannot be used`, and a version must
  have the major version of the module path, `retract example.com/m:
  version "v2.0.0" invalid: should be v0 or v1, not v2`. These errors
  come after the others of the file. `gomodfile::File::parse_main`
  reads the file that way. A version that is not written in full,
  `v1.2` or `latest`, is one that the fixer asks a server about
  (`NeedsGo::Directive("retract")`). For a module of `gopkg.in` the
  fixer looks at what follows the first `-gopkgin-` of a version and
  names that part in its error.
- The same fixer reads every version of a `require`, `exclude` or
  `replace` line, both sides of `replace`, before the line's own
  checks. A path with no major version that Go can read is refused
  with the version the fixer looked at, `require x.y/z/v1: version
  "v1.0.0" invalid: malformed module path "x.y/z/v1"`, where the
  reading without a fixer says `invalid module path`. A version in
  full must have the major version of its path, and the right side
  of `replace` is held to that too: `replace ../d: version "v2.0.0"
  invalid: should be v0 or v1, not v2`. A version of `gopkg.in` in
  the old form becomes what follows `-gopkgin-`, so `as_written`
  finds it not spelled and leaves it to the `go` command. The left
  side of `replace` is still checked for its path before the fixer
  runs. The seeds are at the end of `lines.txt`.
- A `tool` line must name an import path (Go's
  `module.CheckImportPath`), or the `go` command stops with
  `malformed tool path`, after it has looked at the module path and
  before it looks at a `vendor` directory (`tools` in `src/gomod.rs`,
  `NeedsGo::Stops`, in a workspace `NeedsGo::WorkStops`). The package
  need not exist. Where it is loaded, it is one of the packages that
  the pattern `all` names, as if the main module imported it. So for
  a main module from Go 1.17 on, the modules of what it imports must
  be modules that `go.mod` names, or the file needs a change and the
  `go` command stops (`in_all` in `src/tidy.rs`). That shows where a
  pattern names the tool of another module by its directory or path:
  without the `tool` line the listing is answered. An older main
  module and a workspace have no such check.
- An `ignore` line keeps a directory out of a pattern with `...`,
  with all below it: Go's `search.IgnorePatterns`, `src/ignore.rs`.
  `ignore ./x` is the directory `x` of the root of the module,
  `ignore x` every directory of that name, and a line can have
  several names, `a/b`. Go compares texts between slashes, so
  `ignore .`, `ignore ./` and `ignore ""` keep the root of the module
  out, and the last two everything below it too. A directory that a
  pattern names itself, and a package that another imports, are found
  all the same. The lines are those of one module for a whole
  pattern: the last module of the workspace, in the order of
  `go.work`, whose directory the pattern starts in, which is not the
  nearest one where modules are inside each other (`Walk::home` in
  `src/roots.rs`). The lines of a module of the module cache do not
  count where a pattern walks it.

### Exclude lines

What Go 1.27 does with the `exclude` lines of the `go.mod` file of a
main module, found in its source (`modfile.go` and `init.go` of
`cmd/go/internal/modload`) and by hand, and held by the seeds of
`exclude.txt`. In the `go.mod` file of any other module they count
for nothing.

- No `go.mod` file of the build requires a version that a main
  module excludes. Go's `goModSummary` takes such a line out of every
  file it reads: that of a module of the module cache, that of a
  directory a `replace` line names, and in a workspace that of
  another main module too (`Mains::excludes`, used by `summary` in
  `src/modules.rs`, and `drop_excluded` in `src/requires.rs`). The
  lines of every module of a workspace count for all of them.
- Nothing takes the place of the version. A module that was only
  required through such a line is not in the build, and an import of
  one of its packages is the package's error `no required module
  provides package`.
- A line for a version that nobody requires changes nothing.
- A main module's own requirement on a version that it excludes is
  gone as well: Go's `rootsFromModFile` passes over it, with the
  words `ignoring requirement on excluded version`
  (`drop_excluded` in `src/requires.rs`, for a module that is alone and
  for a workspace). For a module that is alone the `go.mod` file
  then needs a change, and the `go` command stops once the packages
  are loaded (`Mains::needs_change`, asked by `check_requirements`
  in `src/tidy.rs`, `NeedsGo::Stops`). A workspace is not stopped,
  and it gives the warning only where its vendor directory is used:
  Go's `initVendor` asks `rootsFromModFile` for each main module,
  which looks at that module's own `exclude` lines alone and warns
  in the order of its `require` lines (`ignored_excluded`).
- Which modules a workspace requires directly is read from every
  `require` line, excluded or not (Go's `directRequirements`,
  `direct_paths` in `src/requires.rs`): in vendor mode a module that one
  main module excludes and another requires directly is no
  `Indirect` module.
- Such a requirement is no repeated one either. A file that names
  the module itself, or one module twice, makes the `go` command
  look at once whether the file needs a change, see "A main module
  older than Go 1.17", and with the excluded line gone it does not:
  Go files of the command line are then read first, and what stops
  the `go` command there is the reason (`NeedsGo::FilesStop`).
- The `go` command reads the version of an `exclude` line as it
  reads that of a `require` line, with its version fixer. So both
  go through `as_written` in `src/gomod.rs`: a version that is not
  written in full is asked of a server
  (`NeedsGo::Directive("exclude")`), and so is, here, one of a module
  of `gopkg.in` with `-gopkgin-` in it, which the fixer cuts. A
  version with the wrong major version for the path is an error of
  the file in Go's words, which `gomodfile` gives.

### A go.mod file with errors

The `go` command reads a `go.mod` file of a main module that has
errors a second time, as it reads the file of a dependency: Go's
`ReadModFile`, which calls `ParseLax` after `Parse` fails. That
reading passes over every line that is not a `module`, `go`,
`require`, `retract` or `ignore` line, and takes a Go version like
`1.28.0-x` or `v1.28x` for `1.28`. Where it is sound and its Go
version is newer than the toolchain, the `go` command says that the
file is for a newer Go and not what the errors are
(`NeedsGo::NewerGo`, `parse` in `src/gomod.rs`, with
`gomodfile::File::parse_main_lax`). Else it says the errors of the
first reading. So `go 1.28` with a `tool` line of two words is a
file for a newer Go, and with a `require` line of one word it is a
file with an error. A file without a `go` line, or with one in a
block, has no Go version for the second reading. The seeds are at
the end of `exclude.txt`, because the recordings for `exclude`
lines found the rule. A workspace is stopped either way.

### The go.mod file of a dependency

What Go 1.27 does with the `go.mod` file of a module that is no main
module, one of the module cache or one of a directory that a
`replace` line names, found in its source (`rawGoModSummary` in
`cmd/go/internal/modload/modfile.go`) and by hand, and held by the
seeds of `depmod.txt`:

- The `go` command reads the file with `modfile.ParseLax` and no
  version fixer, here `gomodfile::File::parse_lax` in `summarise` of
  `src/summary.rs`. Only the `module`, `go`, `require`, `retract` and
  `ignore` lines are read. Any other line or block is passed over,
  whatever it says: a verb that is none, a `replace` line of one
  word, an `exclude` line for a version that is none, a `tool` line
  of two words, a `use` line. A file of a newer Go with a line that
  this Go does not know is read that way.
- A Go version that is not in the form of the go line counts as the
  two numbers it starts with: `1.16-beta` is `1.16`, which makes the
  module one from before pruned graphs, `v1.21x` is `1.21`, and
  `1.99.0-x` is a newer Go than the toolchain, which stops the `go`
  command as `go 1.99` does. `go list` prints the two numbers as the
  module's `GoVersion`. A go line in a block is passed over, and the
  module then has no Go version.
- A version of a `require` line is made full without a question to a
  server: `v1.2` is `v1.2.0`.
- What that reading refuses too is the error of every package that
  needs the module, `example.com/x@v1.0.0: parsing go.mod: go.mod:5:
  usage: require module/path v1.2.3`, and under a go line older than
  1.17 it stops the `go` command. So is a file of the module cache
  without a `module` line or with another module's. Those words are
  not built: `NeedsGo::DependencyGoMod`, and for a directory
  `NeedsGo::Replacement`.

### The toolchain line

What Go 1.27 does with a `toolchain` line, found in its source
(`Select` in `cmd/go/internal/toolchain`, `UpdateGoModFromReqs` in
`modload`) and held by seeds at the end of `seeds.txt`, `work.txt`
and `files.txt` and by `src/tests/toolchain.rs`:

- With GOTOOLCHAIN `local`, which the recorder sets, the line of
  `go.mod` or `go.work` changes no listing, whatever Go it names.
- Where GOTOOLCHAIN lets it switch, the `go` command reads the go and
  toolchain lines of the one file it works with, `go.work` before
  `go.mod`, before anything else and without parsing (Go's
  `GoModLookup`, `gover::lookup`), and runs the newer Go that either
  names. A toolchain line that names no Go stops it then: `invalid
  toolchain`. `gomod::select` leaves all of these to the `go` command,
  and so a go line of `go.work` for a newer Go, which stops a `go`
  command that may not switch (`NeedsGo::WorkStops`).
- `toolchain default` switches nothing.
- The `go` command takes out of `go.mod` a toolchain line that says
  what the go line says, or names a Go older than 1.21 or none, as
  `default` does. It wants the file written when the packages are
  loaded, and stops then (`Alone::drops_toolchain`, which sets
  `Mains::needs_change`). Go files of the command line that stop it
  come first. A `go.work` file keeps such a line.

Still to come, in the order of what real modules ask for, see "Real
modules": the errors for a `go.mod` file of a dependency that does not
read and for a missing `go.sum` line in Go's words, and patterns
with `...` over the modules of the build.

### Vendor directories

`src/vendor.rs` is Go's `setDefaultBuildMod` for the directory beside
`go.mod` or `go.work` (`Vendor`: absent, unused with Go's reason, or
used), `readVendorList` (`Vendored`) and `checkVendorConsistency`
with the root check of `initVendor` (`Vendored::settle`). Go 1.27
rules, from `modload/vendor.go`, `import.go`, `init.go`, `build.go`:

- The directory is used where the go line says 1.14 or later and the
  first line of `modules.txt` (512 bytes) says `## workspace` exactly
  when a `go.work` file is used. Otherwise the reason is `Outside
  workspace mode, but vendor directory is for a workspace.` or `In
  workspace mode, but vendor directory is not for a workspace` (no
  period), and it ends the error for a missing import with
  `-mod=readonly`. A missing `modules.txt` is an empty one.
- `modules.txt`: `# path version [=> new [version]]`, `# path => new`
  for every version; a `# ` line with fewer than two words keeps the
  module before it, one that is no module line clears it. `## `
  lines join their notes: `explicit`, `go 1.x`; a `## go` newer than
  the toolchain stops the `go` command (in a workspace, as any trouble
  with the file does, `NeedsGo::WorkStops`). A package line is one word
  that is an import path. The modules with packages, each at its
  first highest version, are Go's `vendorList`.
- An import that only a module replaced but not required provides is
  no error with `-mod=vendor`: Go's `queryImport` adds the module.
  A module that is alone then wants `go.mod` changed
  (`NeedsGo::Stops`), and in a workspace Go 1.27 panics with `add is
  not empty` (`NeedsGo::WorkStops`, `in_replacement` in
  `src/locate.rs`).
- Any of these stops the `go` command: a `require` line (excluded or
  not) that `modules.txt` does not mark explicit; a `replace` line
  whose `=>` differs from the file's, written as in `go.mod`; an
  explicit module that `go.mod` does not require; a module the file
  replaces that no line replaces; for a module alone, a module with
  packages that is not required at the highest version for its path.
  The lines are those of every main module, and a replacement is
  written as Go shows it, relative to `go.work` in a workspace.
- The graph is the requirements and the modules of the file, each at
  its highest version (`Vendored::build_list`): no module cache, no
  `go.sum`, no spot check (`selection` in `src/tidy.rs`). It is also
  the build list where a directory is looked for in the modules
  (`path_in_cache` in `src/roots.rs`), the versions of `in_replacement`
  and of the check that one module is used for two paths.
- A module alone whose `require` lines name one module twice, the last
  with `// indirect` while another has none, stops the `go` command:
  with `-mod=vendor` a wrong `// indirect` comment is a change to
  `go.mod`, where with `-mod=readonly` it is not
  (`Module::drops_indirect`, `Mains::needs_change`).
- In a workspace the directory is beside `go.work`
  (`Mains::vendor_dir`), the missing-import words say `Go version in
  go.work is at least 1.14 and vendor directory exists.`, and a
  package passed over asks to run `go work vendor`. An import is
  looked for in every main module. No import is marked direct and no
  graph is read after the walk.
- An import is looked for in the standard library, the main module
  and `vendor/<path>` (no check for a nested `go.mod`), in that order,
  and two of them are `ambiguous import: found package P in multiple
  directories:` with the directories. From go 1.23 a package that the
  file does not list is passed over with a line on standard error;
  before, it has no module. A missing import still asks the replaced
  modules (`in_replacement`), then gets the `-mod=vendor` words.
- A vendored package's module has `Path`, `Version`, `Indirect` and
  the `## go` version, no directory, `go.mod`, time or hashes. Its
  replacement has `Path`, `Version`, the same Go version, and a
  directory with its `go.mod` file (`in_vendor` in `src/modinfo.rs`).
- The pattern `./vendor/P` is the package `P` where the file lists
  it, else `directory D is not a package listed in vendor/modules.txt`.
- Every package outside GOROOT is read with `go/build`, never through
  the index (`PackageModRoot` is empty with `-mod=vendor`), so a file
  that `//go:build` leaves out has no syntax error. Whether a
  directory has Go files is still asked of the index (`dirInModule`).
- A file can list a package under a version the main module does not
  require, such as under `# path => dir`. The importing package of
  the main module then gets `imports P from implicitly required
  module` for its first such import (`check_vendored_imports` in
  `src/tidy.rs`).
- Two packages passed over make two warnings whose order is a race
  of the `go` command: left to it (`NeedsGo::UnlistedTwice`).

The recorder's `usesVendor` declines go 1.14 to 1.16 alone. Proof of
the workspace slice: 47 seeds, 60,000 edited records equal (random
seeds 1701 from `vendor.txt`, 1702 and 1704 from `work.txt`), 27 of 28
breaks caught by the seeds; the 28th, a missing hash in front of a
used-twice module (`NeedsGo::Sums`), only by recording 1704. Proof of
the first slice: 30
seeds, 110,000 edited records equal (random seeds 1601, 1602, 1606
from `vendor.txt`, 1603, 1604, 1605, 1607, 1608), 20 of 21 breaks
caught by the seeds; the 21st, a workspace whose module is used twice
while a `go.mod` file of the graph would be downloaded (Go may then
stop over it being for a newer Go: `NeedsGo::Download`), only by
recording 1604.
Seeds in `vendor.txt`; `mutatevendor.go` edits `modules.txt` and the
vendored packages, and can write a file that `go mod vendor` would.

### A main module older than Go 1.17

What Go 1.27 does for one main module whose go line is older than
1.17, or that has none, which counts as 1.16, found in its source and
by hand, and held by the seeds of `unpruned.txt`. A workspace has
none of these rules, whatever the go lines of its modules.

- Before it looks at a pattern or a package, the `go` command reads
  the `go.mod` file of every module below the ones that the main
  module requires, whatever their own go lines say: Go's
  `expandGraph`, here `graph_first` in `src/modules.rs`. The search
  for a package asks for it, and the check after the walk does where
  the command line names no package. A file that is not in the module cache, has no hash in
  `go.sum` or asks for a newer Go stops it, also where no package
  needs the module (`NeedsGo::Stops`). The `go` command asks a server
  for a file that is missing, so with a server that has it the
  listing would go on: the reason is the same.
- An import is looked for in the modules that the graph selects at
  once, not in the required modules first (`locate` in
  `src/locate.rs`). So a module that only a required module names
  can make an import ambiguous with a package of a required module.
- A package may come from a module that `go.mod` does not name. Only
  a package of the main module that imports from such a module has
  an error, "imports ... from implicitly required module". Go's
  `updateRequirements` gives it for the first such import of a
  package and counts the module of every import after that one as
  required directly. A second import from a module that `go.mod`
  does not name therefore makes the file need a change, which stops
  the `go` command, also where both imports are of one module. The
  imports of the test files of a package of the command line are
  held to the same rule on their own, and their error never shows
  (`first_implicit` and `check_imports` in `src/tidy.rs`).
- Every `require` line must name the version that the graph selects,
  or the file needs a change and the `go` command stops. That holds
  for the go line too: a module of the graph written for Go 1.21 or
  later asks for that Go, which the older go line is not, so such a
  main module can only require modules written for an older Go. A
  line for the main module itself stops the `go` command as well,
  where a newer main module passes over it (`check_requirements`).
- With Go files on the command line the `go` command reads the files
  before the graph, so files that stop it are the reason where both
  would. Not so where `go.mod` has a line for the module itself or
  two lines for one module, Go's `hasRedundantRoot`: then the graph
  is read and every line held against it before a file is read
  (`check_lines` in `src/tidy.rs`, `Module::has_redundant_root`). A
  newer main module with such lines reads its files first.
- A `// indirect` comment stays what `go list` says of the module,
  whatever imports from it.
- With a `vendor` directory and a go line from 1.14 the `go` command
  builds from the directory. Below 1.17 the requirements are not the
  whole graph there, so that is left to it (`NeedsGo::Vendor`).

### GOPATH

Without modules a package is found by its import path below a `src`
directory: GOROOT's first, then the one of each entry of GOPATH in
order. `Session::sources` has them, `gopathmode::sources` makes them,
and it declines an entry whose `src` directory is inside another's or
equal to it, since a directory has two import paths there.
`src/gopathfind.rs` is the search and `src/gopathmatch.rs` the
patterns. The rules, from `go/build`, `cmd/go/internal/load` and
`cmd/go/internal/search` of Go 1.27:

- A directory strictly below a `src` directory and not below a
  `testdata` element has the path below it for its import path,
  unless GOROOT or an earlier entry has a directory under the same
  path (Go's `ConflictDir`). The `testdata` rule holds for GOPATH as
  it does for GOROOT. A directory without an import path that is
  named by a relative path is a package named after the directory,
  `_/home/me/gopath/src/x/testdata`, and the `go` command stops with
  `unexpected directory layout` as soon as such a package has an
  import, in a goroutine of its read-ahead too. That is
  `NeedsGo::InGopath`. Named by an absolute path the directory stays
  an absolute path, and the answer is the error `cannot import
  absolute path`, which is listed here.
- An import is first rewritten for the `vendor` directories above
  the importer, up to its `src` directory (Go's `vendoredImportPath`,
  `resolve_import_path`): the nearest `vendor/<path>` that is a
  directory with a Go file in it wins. This holds for any importer
  below a `src` directory, a package of GOPATH as one of GOROOT.
- Then, where a `go.mod` file is above the importer and the path has
  a version element such as `/v2` and is no directory, the element
  is left out if the `go.mod` file of the directory above it declares
  the path with the element (Go's `moduleImportPath`). The file is
  read without a parser: the first line that starts with `module`
  (`declared`).
- A path whose first element is `vendor` and that is asked from
  outside GOROOT
  is looked for in GOPATH first and in GOROOT after. The `go` command
  keeps one answer for a path, so where both have it the answer
  depends on who asked first: `NeedsGo::VendorTwice`.
- The error for a package that is nowhere lists the `vendor`
  directories that `go/build` tried, then GOROOT, then each entry of
  GOPATH. `go/build` tries them only where the `go` command did not
  rewrite the path and the importer is below a `src` directory and
  not below `testdata` (`tried_vendor`). Two importers with other
  lists are `NeedsGo::Lost`, see "Races and a crash of the `go`
  command": `gopathmode::miss` keeps the first text for a path in
  `Session::missed` and declines when a later one differs.
- A pattern that names directories (`./...`, `./x`) walks them, Go's
  `MatchDirs` without modules: no `go.mod` file ends the walk there.
  Each directory becomes its import path where it has one
  (`import_path_of`).
- A pattern that names packages walks GOROOT and then every `src`
  directory of GOPATH, Go's `MatchPackages` (`Search::walk`). `std`
  and `cmd` walk GOROOT alone, `cmd` from `src/cmd`. `all`, `tool`
  and `work` are every package of every root. Directories named
  `.x`, `_x` and `testdata` are skipped, and for `std` the ones whose
  first element has a dot, and `cmd`. A path that an earlier root
  gave is skipped, and the walk still goes below it. `builtin` is
  never matched, nor `runtime/cgo` without cgo, nor for `cmd` a main
  package below `cmd/vendor`. Only a directory without Go files is
  dropped, so a package with an error is listed. `all` and `...`
  match the packages of `vendor` directories, `./...` and `x/...` do
  not (`Matcher`). A subtree that cannot match is not entered
  (`TreeMatcher`, Go's `TreeCanMatchPattern`). A GOROOT without
  `src/cmd` is none of Go's, and `cmd` is left to the `go` command
  there (`NeedsGo::Pattern`).
- Both walks ask only whether a directory has Go files, and read it
  without import comments (`Session::import_walked`, Go's `ImportDir`
  with no mode). The load reads it again with them. So a directory
  whose one Go file imports `C` without cgo and has an import comment
  that is no path is no package for a walk, and is the error `cannot
  parse import comment` when it is named.
- A pattern that matches nothing gives `go: warning: "x/..." matched
  no packages` on standard error and no package. A link to a
  directory that the pattern may match makes the `go` command warn
  and not follow it: `NeedsGo::Irregular`.

With modules the `go` command looks at GOPATH too as it starts. An
entry that is no whole path stops it with exit code 2 whatever it
lists, and GOROOT as an entry has it warn: `check_entries` in
`src/gopathmode.rs` leaves both to it, before anything is read. And
once it works with modules it says `go: warning: ignoring go.mod in
$GOPATH <entry>` where the first entry has a `go.mod` file, and goes
on with modules all the same, since Go 1.27 turns them on a line
before that check (`gopath_warning` in `src/mains.rs`). A recording
with a `go.mod` file in GOPATH found both: before it this crate
listed where the `go` command stops, and left the warning out. It
warns so before it reads any module, also where it then answers
without one, for Go files of the command line with an argument that
is none: with GO111MODULE `on` whatever the directories hold, and
with `auto` where a `go.mod` or `go.work` file is found (`init` and
`warning_unread` in `src/mains.rs`). A later recording found that.

gopls asks `./` and `builtin` for a folder without `go.mod`, and
`./...` and `builtin` for a folder below a `src` directory of GOPATH
where GO111MODULE is not `on` and no `go.mod` or `go.work` file
decides (its GOPATH view). Both are answered here, the second with
the packages of GOPATH that the folder's packages import.

## The loads of gopls

What to build next is measured, not guessed. `tools/markerloads` is a
Go program that is put on the `PATH` under the name `go` while the
reference gopls runs the marker tests. It writes every call down,
hands it to the real `go` command, and for a load also asks this crate
through the benchmark's `json` form, in the same directory and for the
same build. `go summary` then counts. The head of its `main.go` has
the commands.

On 2026-12-09 gopls v0.24.0 ran the `go` command about 3,600 times
for the 408 marker tests, 471 of them loads. No load has an overlay, and every
one runs with GO111MODULE `auto`. The patterns are a directory with
`/...` and `builtin` in 294 loads, which is a module or a workspace,
`./` and `builtin` in 147, which is a folder without `go.mod`, a
directory in 13, import paths in 12 and a Go file in 5. The counts
move by a few from run to run: the last run had 473 loads. This
crate answers 472 of those as the `go` command does, where it
answered 471 of 473 before requirements under an old go line, 468
of 473 before `Request::proxy`, 461 of 470 before
`replace` lines, 463 of 473 before workspaces with requirements, 456
of 471 before `godebug` lines, 451 before Go files as arguments, 439
before workspaces and 291 before listings without modules. It leaves
none to the `go` command. One
load differs: a cgo file that the `cgo` tool refuses, see
"Differences from Go". The load that the old go line gained is a
module for Go 1.14 that requires a module it does not use. The 3 loads that `Request::proxy` gained are
workspaces whose modules require each other at a version nobody
published, with GOPROXY off or a directory without it: the `go`
command looks for the `go.mod` file, does not find it and lists the
workspace all the same. The 4 loads with `replace` lines are one
module that requires the module of a directory beside it, and a
workspace in which a module replaces a module that nothing requires
by one of its own package directories, which has no `go.mod` file.
The stand-in runs the benchmark in its own environment, and the
benchmark makes the `Proxy` of its request from GOPROXY, GONOPROXY
and GOPRIVATE.

## Real modules

The marker tests are gopls's own modules. What a real `go.mod` file
asks for is measured as well: `tools/survey.sh <work directory>`
downloads the modules of `tools/survey.txt`, 38 well-known ones, each
at its latest version from the Go module proxy, into a module cache
of its own, and hands each to `tools/module.sh` with the network
off, which lists it as gopls asks, `./...` with tests, with the `go`
command and with this crate, and compares the two byte for byte. All
of it takes 20 GB and an hour the first time.

On 2026-12-09 31 of the 38 were equal and none differed: `cobra` 155
packages, `gin` 377, `logrus`, `testify`, `mux`, `chi`, `fzf`,
`lazygit` 497, `delve` 433, `caddy` 1,161, `hugo` 3,527,
`prometheus` 1,864, `minio` 1,436, `rclone` 2,209, `nats-server`,
`go-ethereum` 1,593, `pebble`, `badger`, `golangci-lint` 1,550,
`containerd` 1,440, `compose` 1,381, `helm` 1,465, `kind`,
`client-go` 1,162, `grpc` 1,164, `protobuf`, `x/tools` 850, `gopls`
971, `aws-sdk-go-v2`, `telegraf` 6,623, and the root module of the
OpenTelemetry collector, which has no package of its own. Before
`retract`, `tool` and `ignore` lines 23 were equal: 4 of the others
have a `retract` line, 4 a `tool` line and 3 an `ignore` line.
Before `exclude` lines 30 were: 4 of the others have such a line,
and `compose` asked for nothing else. Of the 7 that are left to the
`go` command, 2 have a `replace` line with a version on its right
side (`syncthing`, `loki`) and 2 a `toolchain` line for a Go newer
than 1.27.0 (`cli`, and `traefik`, which has such a `replace` line
too), which the `go` command lists all the same where GOTOOLCHAIN
is `local`. With `replace` lines with a version `syncthing` (740
packages) is equal too, and `loki` stops at a replacement directory
that the proxy's copy lacks. The last 3 say nothing (`etcd`, `terraform`, `consul`):
a `replace` line names a directory of their repository, and the
proxy's copy of a module has none of the modules nested in it and
no `vendor` directory. So `replace` lines with a directory and
`vendor` directories are not measured here. With the `go.mod` file
of a dependency read as the `go` command reads it the 38 gave the
same: no module of the 31 has a dependency whose file only that
reading takes, and none of the 7 was left to the `go` command for
one.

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

On 2026-12-09 all 515 seeds agreed, 234 of `seeds.txt`, 32 of
`outside.txt`, 131 of `work.txt`, 77 of `files.txt` and 41 of
`godebug.txt`, and 39,999 edited seeds of each of the first two
random seeds, byte for byte. The counts that follow are from before
Go files as arguments, `godebug` lines and workspaces with
requirements, see the end of this paragraph for those. 46,198 of those 79,998 ask
for tests and 15,824 have a workspace. This crate and the `go` command
both answer 60,065, and 6,229 of them in a workspace: 1,784 list
packages of two or more main modules, and 711 name the module to `cd`
to for a missing import. Both leave 19,933 to the `go` command for the
same reason, 7,064 of them because `go.work` or a `go.mod` file it
names stops the `go` command. 1,953 records hold two answers: 1,281
are workspaces with more than one reason, see "A workspace in the
recorder", and for the rest see "The read-ahead of the `go` command"
and "Races and a crash of the `go` command". 26,000 more records start
from the seeds of `work.txt` alone, 6,000 of the first random seed and
20,000 of the second: 23,313 workspaces, 9,336 answered by both, 2,887
of them with packages of two or more main modules. With Go files as
arguments 99,992 edited seeds agreed in three recordings: 39,996 and
19,999 that start from the seeds of `files.txt` (`-base files`, the
first and third random seed) and 39,997 from all seeds (the second).
36,136 of them list the package of the command line, 6,703 with its
test packages, 5,170 are the answer for an argument that is no Go
file, and in 10,685 the Go files stop the `go` command. With
`godebug` lines 69,978 edited seeds agreed in four recordings: 19,999
and 19,997 from all seeds (random seeds 501 and 503), 19,982 from the
seeds of `godebug.txt` (502) and 10,000 from those of `work.txt`
(504). 15,066 of them have a `//go:debug` line and 13,041 a `godebug`
line in `go.mod` or `go.work`. 6,026 carry Go's error for a
`//go:debug` line, 1,805 of them for a package that is built for a
test, and both answer 46,915. With requirements in a workspace
119,990 edited seeds agreed in four recordings: 39,995 twice from all
seeds (random seeds 603 and 605) and 20,000 twice from the seeds of
`work.txt` (604 and 606). 57,745 of them have a workspace, and both
answer 25,551 of those: 7,134 list a package of a required module,
1,683 of them modules at two or more versions, 854 a module that is
indirect, and 802 carry the error for an import from a module that
only a required module names. 4,822 workspaces are left to the `go`
command for a download, 839 for a missing hash and 1,760 for a stop
after `go.mod` is read. The recording with seed 605 found a fault
older than workspaces: a module that requires its own path and names
that path's directory of the module cache. With `replace` lines all
595 seeds agreed, 237 of `seeds.txt`, 32 of `outside.txt`, 131 of
`work.txt`, 77 of `files.txt`, 41 of `godebug.txt` and 77 of
`replace.txt`, and 89,996 edited seeds in three recordings: 39,996
from all seeds (random seed 704), 30,000 from the seeds of
`replace.txt` (705) and 20,000 from those of `work.txt` (706).
31,327 of them have a `replace` line, 8,334 of those in a workspace,
and both answer 15,547: 5,699 list a package of a replaced module,
2,764 carry the error for a module that is replaced but not
required, and 720 the one for a replacement without the package.
5,888 are left to the `go` command for a `replace` line that is not
done here and 8,428 for a stop. The recordings before these, made
while the rules settled, found the four older rules of "Replace
lines" and where two reasons meet: each new seed changes what the
random edits reach, and the last 70,000 inputs before the final
rules still showed nine differences of that kind. With
`Request::proxy` all 614 seeds agreed, 150 of them of `work.txt`,
and 139,994 edited seeds in four recordings: 39,997 twice from all
seeds (random seeds 804 and 807) and 30,000 twice from the seeds of
`work.txt` (805 and 806). 16,913 of them have GOPROXY off or a
directory, and both answer 6,497 of those. In 10,051 a module of
the workspace requires a module whose `go.mod` file the cache
lacks: both answer 3,083, 1,075 of them with an error of a package,
3,731 are left to the `go` command as a download and 3,237 for
another reason. The first recording of 30,000 showed 18 differences
of two kinds, see "Where no server can be asked" for the import
that the listing does not follow and "A workspace in the recorder"
for the download that leaves no trace. With requirements under an
old go line all 648 seeds agreed, 153 of `work.txt` and 31 of
`unpruned.txt`, and 149,990 edited seeds in five recordings: 30,000
and 29,998 from the seeds of `unpruned.txt` (random seeds 931 and
941), 39,995 from all seeds (932), 30,000 from those of `work.txt`
(933) and 19,997 from those of `files.txt` (942). 44,615 of them
have one main module with requirements under a go line older than
1.17. Both answer 19,722 of those: 4,822 carry the error for an
import from a module that `go.mod` does not name, 1,291 an
ambiguous import, and 9,118 list a module that is indirect. 22,519
are left to the `go` command for a stop and 1,544 for Go files that
stop it. The recordings before these, about 250,000 inputs made while
the rules settled, found the words of the `go` command for a vendor
directory that does not fit an old go line, the two wordings of a
refused fetch that the rule of `Request::proxy` did not know, see "A
workspace in the recorder", and the check of `go.mod` before Go
files of the command line. With `retract`, `tool` and `ignore`
lines all 692 seeds agreed, 234 of `seeds.txt` and 47 of
`lines.txt`, and 119,995 edited seeds in four recordings: 30,000
and 29,998 from the seeds of `lines.txt` (random seeds 1011 and
1021), 39,997 from all seeds (1012) and 20,000 from those of
`work.txt` (1013). 48,783 of them have such a line in a `go.mod`
file outside the module cache, 27,829 an `ignore` line, 15,060 a
`tool` line and 11,334 a `retract` line. Both answer 33,452 of
those, and 3,267 carry Go's words for a `retract` line that it
refuses. The 20,000 inputs before these found that the `go` command
holds the versions of a `retract` line to the module path, and a
requirement that no server could have, see "Replace lines in the
recorder". The last recording was made after the break rounds had
changed the rule for versions of `gopkg.in`, see "Deliberate
breaks". With `exclude` lines all 748 seeds agreed, 233 of
`seeds.txt` and 57 of `exclude.txt`, and 179,996 edited seeds in six
recordings: two of 30,000 from the seeds of `exclude.txt` (random
seeds 1111 and 1121), two of 39,998 from all seeds (1112 and 1122)
and two of 20,000 from those of `work.txt` (1113 and 1123). 44,636
of them have an `exclude` line in a `go.mod` file outside the module
cache, 10,790 of those in a workspace, and in 37,350 the line names
a version that a `go.mod` file of the input requires. Both answer
20,549 of those, and 9,119 of the answers carry the error for an
import that no required module provides. The first three recordings
were made before the last two rules were known, and 6 of their
89,998 inputs differed then: 4 for a requirement that is excluded
and looked repeated, see "Exclude lines", and 2 for a file with
errors that is for a newer Go, see "A go.mod file with errors". The
last three were made with seeds and edits for both: 4,353 of their
inputs are left to the `go` command for a newer Go, 3,404 of them
with a line that the first reading refuses, and 1,350 have such a
go line and the errors of the file all the same. Never run the
recorder twice at once, also not for the seeds alone: a run clears
the directory that every run works in, and the other one dies or
records nonsense. With the `go.mod` file of a dependency read as the
`go` command reads it all 788 seeds agreed, 232 of `seeds.txt` and
41 of `depmod.txt`, and 109,996 edited seeds in four recordings:
30,000 from the seeds of `depmod.txt` (random seed 1221), 39,996
from all seeds (1222), 20,000 from those of `replace.txt` (1223) and
20,000 from those of `work.txt` (1224). 20,109 of them have a line
that only that reading takes in a `go.mod` file of the module cache,
and 4,062 in the file of a directory that stands for a module.
6,728 have a go line that only that reading takes. Both answer
16,962 of the first and 2,884 of the second. One input of the
109,996 differed, and not over a dependency: a main module named
`gopkg.in/m`, which is no module path, with the line `exclude
gopkg.in/m v2.0.0`. Both leave it to the `go` command, whose version
fixer says `malformed module path` where `gomodfile` says `invalid
module path`. The 30,000 inputs before these showed the same once,
and twice an edit of the recorder that put a go line in the place
of the start of a block, which no reading takes (`wholeGoLine` in
`mutatemod.go`). With the version fixer for `require`, `exclude` and
`replace` lines, see "Retract, tool and ignore lines", all 794 seeds
agreed, 53 of `lines.txt`, and 79,996 edited seeds in three
recordings: 10,000 and 30,000 from the seeds of `lines.txt` (random
seeds 1301 and 1302) and 39,996 from all seeds (1303). 3,267 of them
carry the fixer's `malformed module path`, and the input above
agrees now. With packages in GOPATH all 959 seeds agreed, 58 of
`gopath.txt` and 41 of `outside.txt`, and 139,993 edited seeds in
four recordings: 40,000 from the seeds of `gopath.txt` (random seed
6001), 20,000 from those of `outside.txt` (6002) and 39,996 and
39,997 from all seeds (6003 and 5003). 35,864 of the first have no
modules and files in GOPATH. Both answer 27,419 of those. 6,351 are left to the `go`
command for a directory that keeps its name, 1,755 for a package
that is nowhere, 496 for an import comment, 177 for a path below
`vendor` that GOROOT and GOPATH both have, 72 for the read-ahead
behind an error and 23 for the build that never ends, some for two
of these. The recordings before
these, 323,990 inputs in ten made while the rules settled, found
what "Races and a crash of the `go` command" says of the read-ahead,
the two rules for GOPATH with modules, see "GOPATH", and the rules
of the recorder for them. The last three of the ten, 99,997 inputs,
showed five differences in rules of the recorder alone. Two of the
five are older than GOPATH: two complaints at once in a workspace,
see "A workspace in the recorder", and a version that no server
knows, see "Replace lines in the recorder". Recorded again as edited
inputs with the rules of now, both agree. The first of the four
recordings then showed one input where this crate left out the
warning for a `go.mod` file in GOPATH, before an argument that is no
Go file, see "GOPATH": the four were made before that rule and its
five seeds, and agree with it.
`tools/std.sh` lists a module that imports the whole standard library
of Go 1.27, and every package of that library with its tests, on the
real GOROOT: 2,659 packages, 3,515,446 bytes of JSON, equal.
`tools/module.sh <directory> <patterns>` does the same for any module
of this machine with the real module cache: a module that requires
`golang.org/x/mod`, `x/text` and `x/tools` gave 181 and 201 packages
for two sets of patterns, and one with two package names in its
directory 266 and 286, equal. With `GOWORK=auto` in front it lists a
workspace: the one of the benchmark gave 227 packages from its own
directory and from the directory of its second module, equal, and
one whose two modules require `golang.org/x/mod`, `x/text` and
`x/tools` gave 183 packages for both modules and 47 for the second,
equal. For that one put the `go` binary of Go 1.27 first on the
`PATH` and set `GOPROXY=off GOSUMDB=off`, so that nothing is asked
of a server. The same way, the workspace of the benchmark with a
`require` line in each module for the other at `v0.0.1`, which
nobody has, gave 227 packages with `GOPROXY=off` and with an empty
directory as the proxy, and 133 from its second module, equal.
With `GO111MODULE=off` and a GOPATH of two entries in front, and
the `go` binary of Go 1.27 first on the `PATH`, it lists a folder
below a `src` directory: one whose package imports a package of its
own `vendor` directory, an internal one and packages of both entries
gave 141 packages for `./... builtin`, 139 for `./ builtin`, 140 for
`example.org/...`, 1 for `example.org/app/vendor/...`, 2,658 for
`std`, 902 for `cmd`, 3,270 for `all` and 3,265 for `...`, equal.

After adding a seed, record the gate's files again, and never edit
them. There are twelve, because the gate takes no file over a megabyte
into a test: the seeds of `seeds.txt`, the ones without modules of
`outside.txt`, the ones with packages in GOPATH of `gopath.txt`, the
ones with a `go.work` file of `work.txt`, the
ones that name Go files of `files.txt`, the ones with `godebug`
and `//go:debug` lines of `godebug.txt`, the ones with `replace`
lines of `replace.txt`, the ones with requirements under an old
go line of `unpruned.txt`, the ones with `retract`, `tool` and
`ignore` lines of `lines.txt`, the ones with `exclude` lines,
and with a `go.mod` file with errors, of `exclude.txt`, the ones
for the `go.mod` file of a dependency of `depmod.txt` and the ones
with a vendor directory of `vendor.txt`. `seeds.tsv` is at 935,000
bytes, so a new seed goes into one of the others. A seed is the
start of random edits whichever file it is in, and `-base work`,
`-base files`, `-base godebug`, `-base replace`, `-base unpruned`,
`-base lines`, `-base exclude`, `-base depmod`, `-base vendor`,
`-base outside` or `-base gopath` makes every edited input start
from a seed of that file, which is how to look hard at one kind.

A seed that says `declined=` is not run through Go: the recorder
writes the reason as its answer. So a seed says it only where this
crate alone declines and no rule of the recorder finds the reason
in the files. A seed where the `go` command itself stops says
nothing, and the recorder writes the stop from what the `go`
command printed.

```sh
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds seeds \
    > ../../src/tests/testdata/seeds.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds outside \
    > ../../src/tests/testdata/outside.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds work \
    > ../../src/tests/testdata/work.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds files \
    > ../../src/tests/testdata/files.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds godebug \
    > ../../src/tests/testdata/godebug.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds replace \
    > ../../src/tests/testdata/replace.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds unpruned \
    > ../../src/tests/testdata/unpruned.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds lines \
    > ../../src/tests/testdata/lines.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds exclude \
    > ../../src/tests/testdata/exclude.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds depmod \
    > ../../src/tests/testdata/depmod.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds vendor \
    > ../../src/tests/testdata/vendor.tsv)
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds gopath \
    > ../../src/tests/testdata/gopath.tsv)
```

The table of GODEBUG settings in `src/godebug.rs` is held against
Go's own by an eleventh file. With `-godebugs` the recorder takes the
names of the settings from the source of the Go that runs it
(`internal/godebugs/table.go`), writes each with five values and a
few settings beside them as the `godebug` line of a `go.mod` file,
and records what `go list -m` says: 309 answers for Go 1.27. The
first recording found `multipartfiles` in the table here, which Go's
table has only in a comment.

```sh
(cd crates/golist/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -godebugs \
    > ../../src/tests/testdata/godebugs.tsv)
```

The counts in `src/tests/mod.rs` then change with them. To find the seed
for a break of the code that the seeds let pass, run a large file with
`RECORDED_SHORTEST=<file>` set: `crates/recorded` then keeps the
shortest input that fails.

The recorder runs as root, which can read every file. What happens
with a file that cannot be read is therefore tested in
`src/tests/edges.rs` and not recorded. So is whatever else the recorder
cannot set up.

The module cache of a record is made up as well. A seed holds the
files of a module under `/mc/<module>@<version>/`, and the recorder
adds what a download leaves beside them and the lines of `go.sum`, so
that no seed spells a hash. The `go` command of a record has a module
proxy that the recorder runs on this machine. It has no module, and
it counts: a record for which the `go` command asked it is one that
this crate leaves to the `go` command, whether Go's listing shows what
it failed to download or not.

### The read-ahead of the `go` command

The `go` command loads packages ahead of its listing, in goroutines
(`preload` in `cmd/go/internal/load`). For each one it asks what
module the package is in, and for a module of the cache that reads
the `.info` file or asks the proxy for it. The listing can stop
short of a package that was read ahead: a package with two files
whose names differ only in case gets its error before its imports are
followed. Whether the read-ahead gets to the imports of such a package
is a race between a goroutine and the listing. Measured on 2026-12-09
with 30 runs each: a single package of the command line asked the
proxy 30 times, the first of three 29 times, the second 22, the third
17, and a package that another imports never.

So `src/modinfo.rs` wants the `.info` file of every module that the walk
found a package in, and says `Download` without it. That is more than
the `go` command does in most runs, and never less. The recorder
cannot know which way a run went, so for an input whose cache has a
module without its `.info` file and for which the `go` command did not
ask the proxy, it writes both answers with a line `or` between them
(`lacksInfo` in `main.go`), and the test takes either
(`recorded::compare_file_among`). When the `go` command did ask, the
answer is `Download` alone, which is the half that matters: this crate
must never answer where the `go` command would have gone out. A seed
has one answer, so a seed of this kind says `declined=`, and a seed
that names a file of the download cache as a directory goes without
that file.

Where this crate leaves an input to the `go` command although the
command answers, the recorder has to know: `usesVendor` in `main.go`
is the rule for a vendor directory of an old module, `reason` knows the words of the
`go` command for a vendor directory that does not fit an old go
line, and `canonical` there has the ones
for two test copies without Go files, for a test copy of a package
whose own test has an import cycle, for a question to the proxy and
for a missing line of `go.sum`. The reasons that name a requirement,
a file of the cache or the `go.mod` file of a dependency have no rule,
so the random edits stay away from them (`majorSuffix` in
`mutatemod.go`), and seeds with `declined=` cover them. A new reason of that kind needs
its rule there, or every edited seed that meets it counts as a
difference. A wrong `godebug` line of the main module's `go.mod`
stops the `go` command with `error loading go.mod`, which `reason`
takes for a stop like the others. The random edits add `godebug`
lines that parse, right and wrong, to the `go.mod` file of the main
module and of a required module (`godebugLines` in `mutatemod.go`). `//go:debug` lines are in the pool of lines of a Go file. The
random edits add `retract`, `tool` and `ignore` lines the same way
(`otherLines` in `mutatemod.go`, with `$` for the module path of the
file): each parses, so the file of a required module may get one.
The lines that the `go` command refuses (`wrongLines`) go to the
`go.mod` file of the main module alone, one edit of that file in
twelve, where a `tool` line for a package of the module cache is
written as often. One such edit in three writes a `toolchain` line
that parses in place of a line of `wrongLines` (`toolchainLines`),
and the edits of `go.work` write such lines too. `reason` and `workFatal` take `malformed tool
path` for a stop like the others. An `exclude` line is two edits
of a main module's `go.mod` file in eight (`excludeLineFor`): most
often for a module of the module cache at the version it has there,
so that the line meets a requirement, else for a path nobody has.
`wrongLines` has `exclude` lines that do not parse, and lines that
only the first reading of a `go.mod` file refuses: a verb that is
none, a `toolchain` line with a wrong name, a word after the version
of a `retract` line. One file in three that gets a line of
`wrongLines` gets a go line of `newerGoLines` too, most of them for
a Go newer than the toolchain and some in a form that only the
second reading takes, see "A go.mod file with errors". No such line
has a version that is not written in full: the `go` command asks a
server about it, and its answer then holds the words of a failed
request. The `go.mod` file of a required module, and that of a new
directory which a `replace` line names, gets one edit in four from
`laxLines` and `laxGoLines` (`withLaxLine` in `mutatemod.go`): lines
that the `go` command refuses in the file of a main module and
passes over in any other, and go lines that count there as the two
numbers they start with, see "The go.mod file of a dependency". None
is a line that the reading of such a file refuses too, which has no
rule.

### A workspace in the recorder

A seed of `work.txt` has files beside the module `m`, written with a
`/` in front: `/go.work`, `/b/go.mod`. `$R` is the directory that
holds them all, in a pattern, in a `go.work` file or in the option
`work=`, which is GOWORK. The mode of a record is GO111MODULE, with
`,work=` and GOWORK after it where that is set, and `,proxy=off` or
`,proxy=dir` where the seed has the option `proxy=`. The first is
`GOPROXY=off`, the second `GOPROXY=file://$R/proxy`, a directory the
seed may fill with files written as `/proxy/...`. The option counts
for a workspace alone, like `Request::proxy`.

`work.go` has the rules. Where the `go` command stops and its words
are those of a workspace (`workFatal`), the answer is the one reason
`NeedsGo::WorkStops`. The `go` command may print two complaints
before it stops, one of the workspace and `go: no Go source files`
for the files of the command line, and an edited input has the
reason of each (`printed` in `workAnswer`). Where this crate leaves a workspace to the `go`
command although the command answers, `workDeclines` finds why in the
files: a directive of `go.work`, a `vendor` directory beside it that
the `go` command builds from (`modules.txt` says `## workspace`), no
module. An input can have several of
these, and a stop as well, so the
recorder writes them all with `or` between them and the test takes
any. That is why `src/work.rs` looks for a stop in `go.work` and in
every module before it gives one of its own reasons: for an input
that stops the `go` command, the stop is the reason that is always
among them. One stop comes after the directives of `go.work`: the
`replace` lines of two modules that clash. A `replace` line of
`go.work` for the same module settles them for the `go` command,
which then answers, and the directive is a reason the recorder
always finds. A directive of a module's `go.mod` file that is not done
here has no rule, as with one module, so the random edits do not
write one and a seed with `declined=` covers it.

With requirements the recorder watches what the `go` command does
beside its answer. Its GOPROXY is a server of the recorder that has
nothing and counts what it is asked, and GOSUMDB is off, so the `go`
command takes a file without a hash as it is. A run that asked the
server is a download, whatever it then printed. A run that wrote
`go.work.sum` or changed it met a file without a hash. Where the
`go` command stops over a wrong hash, a line that is no line or a
dependency for a newer Go (`workModuleStops`, `newerDependency`), the
reason is `NeedsGo::Stops`, and a missing hash that it passed over
before the stop counts too (`lacksSum`), because this crate leaves
the input to the `go` command at the first missing hash. The same
holds where it then stops over the workspace (`workFatal`), and where
it answers that a module is replaced but not required: it looked into
that module and kept no hash of it. A missing hash counts only against
the files the `go` command reads, `go.work.sum` and the `go.sum` file
of each module it uses (`usedSums`). A hash file
that is a directory has no rule. The `go` command answers some such
inputs by an accident of its code, this crate declines them all, and
a seed with `declined=` says so.

With `proxy=` no server counts, so the rule for a download is another
one (`lacked`, `cachedFiles` in `work.go`): the `go` command printed
that it could not get a module, in a package's error or as its last
words, or the files of the module cache are not the ones from before
the run, which is what a proxy directory with the file leads to. The
words are `module lookup disabled by GOPROXY=off`, and for the proxy
directory three: `reading file://` for a file that is not there,
`read "file://` for a directory in its place, and the module with
its version, `open` and the path for a file in the place of a
directory above it. The rule first knew only the first of the three,
and edited seeds of a later slice found the other two. A path below
the proxy directory alone is no sign: the `go` command may run
there, and then its errors name such paths. The directories of the cache do not count: the `go` command makes
them before it asks. One download leaves no trace: the `go` command
takes a `go.mod` file from the proxy directory, finds another hash
for it in a file with hashes, stops and keeps nothing. So where the
`go` command stops and the proxy directory has a `go.mod` file that
the module cache lacks (`offers`), a download is among the reasons
of the record.

`mutatework.go` edits a workspace at random: the lines of `go.work`,
the `go.mod` file of a module, with `require` lines among the edits,
a new module with or without its `use` line, a file in any module,
the files of the module cache and every file with hashes
(`mutatemod.go`, which also makes a `go.work.sum` out of a `go.sum`),
GOWORK, the working directory, patterns that name a module by its
directory or path, a `vendor` directory beside `go.work`, and the
proxy (`editProxy`: off, a directory or servers, most times with a
`go.mod` file taken out of the module cache and now and then put into
the proxy directory). An import of an edited file names a package of
another module of the workspace one time in three.

### Replace lines in the recorder

This crate leaves a file with `replace` lines to the `go` command for
reasons the `go` command does not share: it answers for a directory
without a `go.mod` file, and it meets two lines that clash only when
it looks the module up. So every such reason is one that `replace.go`
finds in the files, with the same rule as `src/replace.rs`: a right
side with a version or an absolute directory that is not clean
(`replaceDeclines`), a right side that is no directory (the same),
where a main module has a `require` line (`requiresModules`) the
first directory without a regular `go.mod` file or with one that
does not read as the file of a dependency (the same, and `parses`
asks the `go` command: `go mod edit -json` takes what both of its
parsers take, and for any other file a module made for the question
requires a copy of it through a `replace` line, and `go list -m all`
says `parsing dep/go.mod` or does not), lines of two
modules of a workspace that clash (`replaceClash`), and one
directory for two modules (`replaceShares`). `replaceDeclines` looks
at the text of every line before it looks at a directory, as `lines`
in `src/replace.rs` does: a missing directory in the first line and
a version in the second is the directive. `unplaced` finds a
required module whose path no server could have (`placeable`: a
first element without a dot, an element that is empty or starts or
ends with a dot, or a byte that no module path has), and that no
line replaces: `src/gomod.rs` leaves it to the `go` command by the
same name, and an edit that takes a `replace` line away leaves such
a requirement behind.
The lines of `go.work` (`replaceLinesOf`) go through the same rules
with the directory of `go.work` (`linesDeclines`, whose reason for a
line it does not read is `the directive replace in go.work`); a
module's line for a module that `go.work` replaces does not clash
(`replaceClash`), and `replaceShares` and `unplaced` count them too.
`mutatework.go` adds them from `workReplaceLines`.
`replaced` puts the reasons in the place of the answer for one main
module, and `workDeclines` adds them for a workspace. An edited input
has every reason that holds with `or` between them, and the stop of
the `go` command where it stops. A seed has one reason, and the
recorder refuses a seed with two. That is why a rule must not depend
on what the walk finds: the recorder could not follow it.

`isAsked` is the rule for a version on either side that is not
written in full and for a line to the module `go` or `toolchain`.
The version fixer of the `go` command asks a server for the full
version of the left side, and where none knows it the complaint is
among the errors of `go.mod`, with the address of the server.
`askedInVain` in `main.go` takes such a line out of the errors, since
`gomodfile` has no error for it, and a file with no other error has
the reason of the `replace` line.
A line for the module `go` or `toolchain` has no rule, and the
random edits stay away from it.

In a seed, `$R` in a `go.mod` file is the directory that holds all
files, as in `go.work`, for a line with an absolute directory.

`mutatereplace.go` edits the lines at random, one time in five for an
input with a `go.mod` file and more often for one that has such lines
already: a new line for a module of a small list or for the module
of a package of the module cache, most often with the `require` line
that goes with it, a directory out of those with a `go.mod` file,
written as a relative path, now and then as an absolute one, a
directory that is not there, or a version on either side. It also
changes and removes lines, and writes the `go.mod` file of a new
replacement. The packages of the directories are among the imports
and patterns that the other edits pick from (`names.local`).

### Go files in the recorder

`named.go` says what the `go` command makes of its arguments
(`named`): patterns, the answer for an argument that is no Go file,
a stop before any `go.mod` file is read, or the package of the
files. `checkNamed` holds the `go` command to it, so a rule that is
wrong there stops the recording and does not write a wrong record.
The order of the reasons is the order of the `go` command, and
`src/named.rs` keeps it: the arguments, then the modules, where a
`go.mod` file that names one module at two versions stops, then the
imports of the files, where a NUL byte or no file left stops
(`scanStops`), then the walk, and only then the place of the files:
`placed` gives the reason for a directory of GOROOT or GOPATH to an
input that the `go` command answers. Where the `go` command fails,
the reason for the files yields to requirements under an old go line
and to a `vendor` directory, which this crate finds first.

`editFiles` in `mutate.go` puts Go files in place of the patterns of
an edited seed, and an edit of the patterns keeps arguments that are
files three times in four. A seed without `declined=` is a start of
edits, so none of its arguments may be one that the recorder has no
rule for once an edit takes the Go files away. `a.go/...` beside a
Go file was such an argument: alone it is a pattern with `...` that
is no directory, which this crate leaves to the `go` command with
modules and the recorder cannot tell. The seed names `a.go.x` now.

### Races and a crash of the `go` command

Without modules the `go` command has six more answers that are no
answer. This crate leaves each to it, and the recorder has a rule for
each in `gopath.go`.

`NeedsGo::Lost`. A package below a `src` directory imports a path
that neither GOROOT nor GOPATH has. The error names the `vendor`
directories above the package that asked, and the `go` command keeps
one answer for a path, the one of whoever asked first. Its read-ahead
asks in goroutines, so with two importers whose lists differ the text
is one of two. The linker's imports count: a program for `arm`
imports `math` without a line that says so. The rule is
`losesImport`, which makes the list of every importer (`vendorTried`)
and gives the reason where two differ.

`NeedsGo::VendorTwice`. A path whose first element is `vendor` is looked
for in GOPATH first when the importer is outside GOROOT, and in
GOROOT first otherwise, and again one answer is kept for the path.
Where GOROOT and GOPATH both have the directory, the package is one
or the other. The rule is `listsVendorTwice`.

`NeedsGo::InGopath`. A directory below a `src` directory that keeps
the name of a directory (`_/home/me/gopath/src/x/testdata`) is a
package with a root and a path that is not below it. The `go`
command stops with `unexpected directory layout` when such a package
has an import, and may do so from a goroutine of the read-ahead
before or after it printed an error of its own. The rules are
`listsGopath`, for a listing that shows such a package, and
`stopsOverLayout`, for the stop.

`NeedsGo::ImportComment`. A directory is read with its import comment,
and the `go` command keeps one reading for a directory. Where two
written paths lead to one directory and the comment refuses one of
them alone, the package has the error or not by which path read first.
`Expected::same_for` in `src/gopathmode.rs` finds it on the second
path. A directory that fails to read for another reason is no such
case, because that error wins either way. The rule is `splitsComment`.

`NeedsGo::ReadAhead`. The `go` command reads the imports of a package
ahead of its listing, in goroutines, and what it reads first of a
directory decides the error of an import comment. Normally the listing
follows the same imports, so both ask the same. Not so for a package
whose loading an error ends before its imports: two file names that
differ in case alone, a file or directory name the `go` command would
not hand to a tool, an import path that differs from another in case
alone, a moved command, a program that cannot be linked (`open` in
`src/load.rs` gives `None`). The listing never asks for the imports
of such a package, and the read-ahead asks or not, by a race: Go's
`loadImport` reads ahead only where it was the first to read the
package, and a goroutine only where the package read without an
error. With `./other` imported by such a package and `other` named
by a pattern too, with an import comment `./other`, `other` had the
error of the comment in 4 of 6 runs. So without modules a package of
this kind with an import other than `C` and `unsafe` leaves the
listing to the `go` command (`check_read_ahead` in `src/load.rs`),
whatever the imports are. With modules no import comment is read.
The rule is `readsAhead`, which makes the checks of the `go` command
again on what the listing shows, since such a package may show an
error that it had before.

`NeedsGo::EndlessBuild`. The `go` command gives a package that is
imported by a path that is not clean the error `non-canonical import
path`, and it does so in place of an error the package already has.
When that was the error of an import cycle, the package is in a cycle
and no longer says so. The build (`CompileAction` in
`cmd/go/internal/work`) follows the imports of every package but the
ones with the error of a cycle and remembers a package only when it
returns, so it never returns: `fatal error: stack overflow`, in Go
1.27. `has_open_cycle` in `src/order.rs` walks as the build does and
finds a cycle among packages without that error. With a module the
`go` command refuses a path that is not clean before it loads the
package, so the walk is made without modules only. The recorder sees
the crash and writes the reason (`endless`). It has no listing then,
so for an edited seed it also takes each of the other reasons without
modules, which this crate may meet first.

For an input without modules the recorder joins every reason that
holds with `or`, as it does for the read-ahead: `listsGopath`,
`listsVendorTwice`, `splitsComment`, `losesImport` and `readsAhead`
for what the listing shows. `splitsComment` counts the own path of every package
that a pattern lists as one of the paths to its directory, so `all`
over a package and its importer by another path is such a case. For
a package that keeps the name of its directory it counts the name
that the walk of a pattern such as `../...` gives the directory
(`walkedAs`). And it reads the imports of the Go files, because a
file that writes both `q` and `x/vendor/q` shows one line for the two
in the listing (`writes`). `losesImport` passes over the `C` of a file that
uses cgo, which the `go` command looks for only where a test file
imports it. A path that the `go` command made of a path with a
version is asked for without `vendor` directories, and with them
where a file also writes the path itself. `readsAhead` takes a
package with an error for one whose loading ended early where the
build is one whose programs cannot be linked and the package is a
program, since it shows the error it had before (`endsEarly`). Of
packages whose paths differ in case alone the one that is loaded
first is whole, so the rule counts the ones that show the collision
(`collides`). A
seed has one answer, and the recorder refuses a seed with two
reasons. With a `go.mod` file and GO111MODULE `auto` an input below
GOPATH has modules: `dedup` in `mutate.go` turns a pattern of
packages into `./...` there, since this crate leaves those patterns
to the `go` command with modules and the recorder has no rule for it.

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

The test variants got their own rounds the same day. Of 200 breaks of
the code that `-test` added, 170 compiled, and the 176 seeds of then
let 21 pass. Four seeds, a table row and an edge test later, 161 of
191 compiled and 13 pass, and none of them changes an answer: seven pass on a fault that only a loader
mistake gives, two look up a package that exists, two turn the order
of names that are the same, one adds a filter that keeps everything
and one allows the root of the command line an import it does not
make. The seeds are for the cycle that a test makes in a package a
second tested package imports, a program whose test imports a package
that imports the program, two syntax errors in one test file, and a
function named `Test`.

Required modules got two rounds on 2026-12-09. Of 316 breaks of the
code they added, 262 compiled, and the 222 seeds of then let 43 pass.
Twelve of the 43 came from a swap of the script that changes nothing,
a filter that keeps everything before the real one, which the script
no longer makes. Reading the rest by rule removed three checks that
could never change an answer: the graph read after a failed spot
check, which always ends in a higher version than `go.mod` names, a
second place that stopped for a dependency written for a newer Go,
and the test for the highest of two requirements of one module, which
stop the `go` command anyway. It added table rows for the spelling of
a version, the host name of a module path, the time of a `.info` file
and a go line with two comments, and six seeds: a graph with one
`go.mod` file missing, a `go.mod` file from before modules, a
dependency that requires a module the main module does not name, a
`vendor` directory deep in the module cache, a module below a
required one that asks for more than the main module, and the same
below a module without a go line. After that 242 of 294 compile and
13 pass, none of which changes an answer: four pass on an error that
a later step meets again or that no test provokes, three are in a
value that does not show (a capacity, a file name in a dropped error,
a module described twice), three change a check that cannot fail
here, two are an order or a rule of the toolchain module that does
not show, and one is the text for an import with `@` named above.

The recordings that followed the rounds found seven things that
neither the rounds nor the earlier recordings had, each in one to nine
of 40,000 records. A package that says it is binary-only and has no Go
file but a test file gets no error from the build, where one without
the line does. The `go` command asks the proxy from its read-ahead,
see above. `Disk` gave up on a directory when a file in it went away
between the listing and the look at the file, which hid a module in
`/tmp` while the recorder worked there. A package that imports itself
and the tested package gets a copy for the test whose import of itself
is the copy only where it comes after the import that made the copy.
And the build does not look at the imports of a package in an import
cycle, so a package without Go files that only such a package imports
gets no error. The sixth is a race inside the `go` command, see
`NeedsGo::TestCycle` under "What is done here": its answer for one
input was one text in 21 of 40 runs and another in 19. The seventh:
of two parser errors in a test file the `go` command shows the first
by file name, and a `//line` directive can give the later one the
earlier name. Each has its seed or test now. Three of them came from
seeds added for the ones before: an edited seed is only as odd as the
seed it starts from, so a new seed is worth a new recording. Five
recordings of 60,000 in a row each found one or two, all in packages
that do not build. The next recording is likely to find another.

Listings without modules got three rounds on 2026-12-09, 130 breaks
of the code they added in this crate and in `gobuild`, of which 107
compiled. The seeds of then let 14 pass. Two were real. A local import
skipped the lookup of the `vendor` directories, which the `go` command
makes for the test imports of a package of GOROOT that is not loaded
for its tests, so `./inner` there is `odd/vendor/./inner`. And the
check for SWIG files and `//go:debug` lines ran after the check for a
package without Go files, where the build of the `go` command runs
its tools first: a package with SWIG files and test files alone that
another package imports has SWIG run, and this crate answered with
`no non-test Go files`. That one is as old as the crate and was in a
listing with modules too. 60,000 edited seeds met it once. Twelve
seeds came from the rounds. What still passes changes no answer: a
`//` comment skipped to its end or one past it, a word of an import
comment that may be empty, and checks that a later step repeats.

Workspaces got two rounds on 2026-12-09. Of 108 breaks of the code
they added, 88 compiled, and the 45 seeds of then let 12 pass. Reading
them by rule removed one check, for a directory that `go.work` names
twice, which gives a module path twice and stops for that anyway. It
added an edge test for a module written for a newer Go than an old
toolchain, and five seeds: a first module that is left to the `go`
command while a later one stops it, a directory named `vendorx`, a
pattern outside two module roots, two module paths of the same
length that both contain a directory, and a missing import behind
the test of a root. The second round rewrote the breaks that had not
compiled: 26 of 27 compiled and 3 pass. One gave the last seed, a
module without a go line under a `go.work` file for go 1.20. What
still passes changes no answer: the node a test's imports are walked
from, a second look for Go files in a directory that has some, the
requirement code asked for the one module of a workspace, which has
no requirements, and a default go line that both sides of a
comparison share.

Go files as arguments got two rounds on 2026-12-09, 101 breaks of
the code they added here and in `gobuild`. Of the first 72, 61
compiled, and the 62 seeds of then let 19 pass, 9 of which a
recording of 40,000 caught. Sixteen seeds came from the rounds, one
of them in `seeds.txt`, among them the
order of the roots in a workspace, `-tags=cgo` without cgo, a module
named `Command-Line-Arguments`, the tests of the roots that are not
walked, with a module that would be downloaded behind them, a
requirement written twice, a module at two versions, a file named
once by its name and once by its whole path, two arguments that are
no Go files, a nested module of a workspace whose root is the
directory, test files beside the named one, and a file of GOROOT
below a `go.mod` file that stops. The second round took the 9, the
survivors and the 11 that had not compiled, rewritten: all 29
compiled and 3 passed. Two gave the last seed. What still passes
changes no answer: `"."` for `""` where both mean the root of a
module, and a filter that keeps everything.

A recording made after the rounds found the Fortran files of
"Differences from Go". 60,000 records before it had not.

`godebug` lines got three rounds on 2026-12-09, 101 breaks of the
code they added here and in `gobuild`. Of the first 81, 76 compiled,
and the 38 seeds of then let 14 pass, one of which a recording of
20,000 caught. Three seeds, more lines in a fourth and a test came
from them: a wrong `godebug` line beside a requirement, `//line`
directives that name files above the directory of the package, so
that the directories above it are shortened too, a key with a comma
beside a value with a space or a comma, a comment `//go:debugx` with
a space after it, two comments `//go:dummy`, and `replace_prefix` on
a text with the directory behind a space, which no record can hold
since a record does not know the directory it is made in. The second
round took those and the breaks that had not compiled, rewritten,
the third the first look at a comment's third byte: all 20 compiled
and none passed. What still passes changes no answer: the order of
the settings seen so far, which holds each once, two shortcuts that
Go has too, a text without the directory and a directory that is not
shorter from the working directory, and the choice between the error
of a `//go:debug` line and the one for a package without Go files,
which never meet because a line is in a Go file.

Workspaces with requirements got three rounds on 2026-12-09, 135
breaks of the code they added. Of the first 93, 84 compiled, and the
121 seeds of then let 17 pass, 4 of which a recording of 40,000
caught. Eleven seeds came from the rounds, two of them in
`seeds.txt`: a module that only the second main module requires
without `// indirect`, three shapes of the second reading (a module
read before whose version rose, a module of an earlier round that
names one whose version rose later, and a module read at one version
while the build takes another), a `go.mod` file of the graph without
a hash where no import needs the graph, a directory outside the
modules and a main module named like a package of the standard
library, each beside a missing module, a `go.sum`
file that is a directory, a `replace` line beside a requirement
written in another way, a directory of the module cache for the path
of the main module, and a missing hash that nothing asks for. A
twelfth came from a recording, a missing module beside one for a
newer Go, and a thirteenth from the last recording, a module that
requires its own path with that path's directory of the module cache
as a pattern, which two more breaks then held. The breaks also showed code that changed nothing, which
went: two tests in the second reading that the selection already
makes, one for a version of Go there, and two shortcuts for a
workspace without requirements, whose graph is empty and costs 0.007%
of a listing to ask. The second round took 33 breaks, the survivors,
the ones that had not compiled and the code written since, and 8
passed, 2 of them caught by the recording. The third took 9 and none
passed. What still passes changes no answer: the second reading for
one main module, whose `go.mod` the `go` command would want changed
in that case, a package of a required module counted or not where a
main one is there too, the order of two reasons of a module of the
workspace, and a missing module as the trouble of the graph of one
main module, where the stop it replaces is a reason as well.

`replace` lines got three rounds on 2026-12-09. Of the first 108
breaks of the code they added, 105 were caught, 1 did not compile
and 2 passed, one of which gave a seed: a module path the `go`
command refuses beside two lines that clash and a requirement under
an old go line. Then the marker tests showed a rule that left too
much to the `go` command, a directory without a `go.mod` file for a
module that nothing requires, and the rule and its breaks changed.
The last round took 126 breaks against the final code, the ones
that had not compiled rewritten, and all compiled. The 71 seeds of
then let 4 pass, one of which gave a seed, a file where a directory
should be. Five more seeds came from the recordings between the
rounds: a wrong `godebug` line beside a module path the `go` command
refuses, with and without two lines that clash, a missing directory
in the line before one with a version, a `replace` line of `go.work`
over two modules whose lines clash, and a requirement of a path that
no server could have beside a line for another version. With them
123 are caught by the seeds, and the 3 that pass also pass 89,996
edited seeds. They change no answer: a
choice between two lines that are the same when it is made, and
which of two reasons is named for a workspace that has both, where
the recorder takes either.

`Request::proxy` got four rounds on 2026-12-09, 48 breaks that
compiled, counting each once. Of the first 43, 33 compiled, and the
145 seeds of `work.txt` of then let 4 pass, 2 of which a recording
of 70,000 caught. Five seeds came from the rounds: a `go.mod` file
from before modules in the cache where a server could be asked, one
main module beside a `go.work` file with GOWORK and GOPROXY off,
with a module that the cache lacks and with requirements whose
sorted order decides, a directory where the proxy would have the
file, and two main modules whose paths sort another way than their
directories. Three more came from the first recording, see "Where
no server can be asked": the import that the listing does not
follow, and the same import in a test file with and without
`-test`. With them 45 are caught by the seeds, and the 3 that pass
also pass the recordings. They change no answer: `Unreachable` for
one main module, which `absent` never gives, which of two reasons a
workspace with a missing hash and a missing module is left for,
where the recorder takes either, and a path with two slashes.

A main module older than Go 1.17 got four rounds on 2026-12-09. Of
the first 28 breaks, all of which compiled, the 26 seeds of
`unpruned.txt` of then let 5 pass, and so did 60,000 edited seeds.
Two were calls that nothing needed, the graph read before the
patterns and before the files of the command line: the check after
the walk asks for the graph anyway, so both calls went. One was a
test that the check of the `require` lines makes again, the version
of a required module against the selected one, and it went too. Two
gave seeds: a module of a workspace with an old go line, which must
not get these rules, and a requirement of the main module itself
whose module the cache has, because without it the graph stops the
`go` command first. A recording then showed the check of `go.mod`
that comes before Go files of the command line (`check_lines`), and
of 11 breaks of it one did not compile and one passed: the check
tested for a newer main module, which it treats no other way, and
for two versions of one module, which the lines held against each
other show too. Both tests went. Against the final code 36 breaks
compile, 26 of the first list and 10 of the check before the files,
and the seeds catch all of them.

`retract`, `tool` and `ignore` lines got four rounds on 2026-12-09,
63 breaks that compiled, counting each once, in `src/ignore.rs`,
the walk of `src/roots.rs`, `src/gomod.rs`, `src/work.rs`,
`src/tidy.rs` and the fixer of `retract` lines in
`crates/gomodfile`. Of the first 44, the 40 seeds of `lines.txt` of
then let 1 pass, and so did 89,997 edited seeds: an interval whose
low end alone is not written in full. The next rounds let 3 more
pass, all in the rule for a version of `gopkg.in` from before
modules, which this crate then left to the `go` command. The `go`
command does not ask a server about such a version, so the rule
became Go's own, see "Retract, tool and ignore lines". Seven seeds
came from the rounds. With them 61 are caught by the seeds, and the
2 that pass change no answer: the `tool` lines of a module of a
workspace, which no check reads, and the module whose `ignore`
lines count for a walk that starts in no main module, which enters
none.

`exclude` lines got four rounds on 2026-12-09, 48 breaks in
`src/gomod.rs`, `src/mains.rs`, `src/modules.rs`, `src/tidy.rs` and
`src/work.rs`. The 29 seeds of `exclude.txt` of then let 7 pass. A
recording of 39,997 edited seeds caught 6 of them, and each gave a
seed: the lines of the second module of a workspace, the
requirements of the other module, a second `exclude` line alone and
in a workspace, and a module of `gopkg.in` with a version from
before modules. The seventh passed the recording too. It kept a
requirement that had been taken out of the file of a module that is
alone, and such a module stops the `go` command whatever is listed.
The code that took it out went, as dead, and that was a mistake
that the next 90,000 edited seeds showed in 4 of them: with the
requirement in place, a file that names its own module looked like
one with a repeated requirement, and stopped before Go files of the
command line were read. A break that changes no answer of 40,000
records is not proof that the code does nothing. The requirement
is taken out again, in one place for a module that is alone and for
a workspace (`drop_excluded`), and five seeds with Go files hold it.
That code and the second reading of a `go.mod` file with errors got
61 breaks more, 23 here and 38 in `crates/gomodfile`. The seeds of
then let 4 pass. One gave a seed, a file with an error whose go line
is the toolchain's own version, which is not newer. The other 3
change no answer: `Mains::needs_change` set for a workspace, which
nothing asks, a `retract` line read the lax way in a `go.work` file,
which has no such line, and a Go version without a dot, whose first
number already takes every digit.

Packages in GOPATH got three rounds on 2026-12-12, 122 breaks of
`src/gopathfind.rs`, `src/gopathmatch.rs`, `src/gopathmode.rs`, the
walks of `src/roots.rs` and, in the last round, the read-ahead
decline of `src/load.rs` and the two rules for GOPATH with modules.
Of the first 72, 55 compiled, and the 40 seeds of `gopath.txt` of
then let 23 pass. Ten seeds came from them. The second round took
the survivors and the ones that had not compiled, rewritten, 37 in
all: 36 compiled and 7 passed. The third took 13 of the code written
since: 12 compiled and 5 passed. Nine more seeds came from the two,
among them a path that loses its version and then is nowhere, which
gets no `vendor` lines, an absolute import with a version element, a
package with an error before its imports that imports `C` and
`unsafe` alone, and the `src` directory of GOROOT named by a relative
path. Three checks went, since nothing could reach them: a second
decline for a directory without an import path in `import_path_of`,
a test for a local import in `dir_of`, and one for a working
directory of `.` in `Begin::of`. What still passes changes no
answer: the `src` directory asked for its own `src` directory, a
link named like a Go file in a `vendor` directory, which no record
can hold, an empty path looked for in GOROOT, whose `go.mod` file
declares no version, and guards that a later step repeats.

The reading of a dependency's `go.mod` file is one call in
`src/summary.rs`, and the seeds of `depmod.txt` catch both ways to
get it wrong: with the reading of `gomodfile::File::parse` in its
place 27 of the 41 differ, and with the reading of a main module's
file, which holds `retract` lines to the module path, one does.

## Benchmark

```sh
G=$(GOTOOLCHAIN=go1.27.0 go env GOROOT)
cargo run --release -p golist --example bench -- time $G <module> ./...
(cd crates/golist/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . <module> ./...)
```

The first case is a module of three files that imports `net/http`,
with a test file that imports `net/http/httptest`, listed with `-test`
as gopls asks: 223 packages. The second is a module of two files that
requires `golang.org/x/mod`, `x/text` and `x/tools` and has them in the
module cache: 181 packages, 27 of them from the cache. The third is
the three files of the first in a folder without `go.mod`, listed as
gopls lists such a folder, with `GO111MODULE=auto` and the patterns
`./ builtin`: 224 packages. The fourth is a workspace of two modules,
the first case with one more import and the module it names, listed as
gopls lists a workspace, with `GOWORK=auto` and the patterns
`<module>/...` for each module and `builtin`: 227 packages. The fifth
is one file of the first case named by its whole path, as gopls asks
for a file that no package has: 190 packages. The sixth is a
workspace of two modules that require modules: the second case with
one more import, and a module that requires `golang.org/x/mod` too,
listed as the fourth is: 183 packages. The seventh is the second
case with one more requirement, a module that a `replace` line puts
in a directory beside it: 182 packages. The eighth is the fourth
with a `require` line in each module for the other at a version
nobody has, and GOPROXY off, which is the shape of gopls's own test
workspaces: 227 packages. The ninth is a module with the go line
1.16 that requires five modules written for a Go older than 1.21,
`go-cmp`, `toml`, `structtag`, `camelcase` and `uritemplate`, and
imports a package of each and `net/http`: 233 packages. On
2026-12-09, lowest median of five or
six runs of each, ten for the fourth, seven for the fifth:

| | this crate | `go list`, caches warm |
| --- | --- | --- |
| time, no requirements | 47.7 ms | 72.9 ms |
| time, with requirements | 44.3 ms | 68.9 ms |
| time, no module | 45.3 ms | 114.6 ms |
| time, workspace | 44.3 ms | 68.2 ms |
| time, a Go file | 40.6 ms | 74.6 ms |
| time, workspace with requirements | 46.8 ms | 74.3 ms |
| time, a replaced module | 54.2 ms | 85.2 ms |
| time, workspace, no server | 48.6 ms | 72.3 ms |
| time, an old go line | 47.1 ms | 67.9 ms |
| peak memory, no requirements | 7.5 MB | 31.1 MB |
| peak memory, with requirements | 6.8 MB | 28.9 MB |
| peak memory, no module | 7.4 MB | 28.8 MB |
| peak memory, workspace | 7.7 MB | 31.9 MB |
| peak memory, a Go file | 6.9 MB | 28.9 MB |
| peak memory, workspace with requirements | 7.0 MB | 28.2 MB |
| peak memory, a replaced module | 6.4 MB | 29.4 MB |
| peak memory, workspace, no server | 7.3 MB | 31.6 MB |
| peak memory, an old go line | 7.7 MB | 31.2 MB |

The machine was slower that day than the day before, when the first
case took 38.8 ms: the code of the day before, built again and timed
in turns with this one, took 48.6 ms against 48.9, and one listing is
207.4 million instructions before required modules and 208.7 million
with them (`valgrind --tool=callgrind` on the `json` form). The second
case is 176.6 million. Peak memory here is the highest `VmHWM` read
from `/proc` while the listing ran, which can miss the last
millisecond, and for the `go` command the one the system reports. The
code of the day before reads 7.3 MB for the first case the same way.

The third row was timed later that day on a quieter machine, when the
first case took 40.8 ms here and 70.3 ms with the `go` command. So a
folder without a module costs a tenth more than a module here, since
every directory of GOROOT is read as `go/build` reads it and with its
import comments, and the `go` command takes two thirds longer than for
a module, since without modules it reads an import with `go/build`
and not through its index (`loadPackageData`). The first case costs
what it did before listings without modules: 40.8 ms against 42.1 ms
for the code before, timed in turns, and 209.1 million instructions
against 208.8 million. The second case is 176.9 million against
176.8 million. The `go` command does not switch toolchains without a
module, so `GOTOOLCHAIN=go1.27.0 go list` in such a folder is the Go
of the machine. `tools/gobench` is right all the same, because
`go run` puts the toolchain it switched to first on the `PATH`.

The fourth row was timed after workspaces were built, in turns with
the first case, which took 43.1 ms here and 70.8 ms with the `go`
command. A workspace costs what a module costs: 210.4 million
instructions against 210.6 million for the first case. The other
cases cost what they did before workspaces, counted against the code
before: 210.6 million instructions against 210.5 million for the
first, 178.4 against 178.3 for the second and 249.2 against 249.4
for the third. `tools/gobench` and the benchmark both take GOWORK
from the environment, and `tools/module.sh` takes it too and says
`off` where it is not set.

The fifth row was timed after Go files as arguments were built, in
turns with the first case, which took 51.4 ms here and 86.4 ms with
the `go` command on a slower machine. Six of the seven runs for a
file were between 46.7 and 47.9 ms here and between 75.1 and 79.3 ms
with the `go` command. Its peak memory is read from `/proc` for both.
A file costs 178.7 million instructions. The other cases cost what
they did, counted against the code before: 210.96 million
instructions against 210.92 million for the first, 178.76 against
178.71 for the second, 249.80 against 249.46 for the third and
210.93 against 210.86 for the fourth.

`godebug` lines cost a listing nothing that can be timed. Counted
against the code before, the five cases take 211.41 million
instructions against 211.32 million, 179.20 against 179.14, 250.01
against 250.14, 211.46 against 211.34 and 178.81 against 178.71,
which is within 0.05%. Timed in turns on a noisy machine, six runs
each, the first case took 51.3 ms here against 53.0 ms for the code
before and 83.5 ms for the `go` command. The first version looked at
every comment above a package clause in full and cost 0.3%: a
listing reads some 1,500 files, and a doc comment is a comment for
each of its lines. `gobuild` now looks at the third byte first.

The sixth row was timed after workspaces with requirements were
built, in turns with the first case, which took 51.8 ms here, 54.5 ms
with the code before and 82.1 ms with the `go` command on a noisy
machine. For the `go` command GOPROXY and GOSUMDB were off, and it
wrote no `go.work.sum`: the `go.sum` files of the two modules have
every hash. The sixth case is 173.0 million instructions. The other
five cost what they did. Three counts of each, lowest first for the
code before and then for this one, in millions: 211.89 and 212.14,
179.85 and 179.98, 250.72 and 250.85, 205.24 and 205.25, 178.79 and
178.77. Two counts of one binary differ by up to 0.18%, since the
hash maps start from a random state, so these are the same.

The seventh row was timed after `replace` lines were built, in turns
with the first case, on a machine that was a third slower than for
the rows above: the first case took 66.8 ms here, 67.8 ms with the
code before and 94.8 ms with the `go` command. So the row is to be
read against those, not against the rows above it. The seventh case
is 173.4 million instructions. The other six cost what they did.
Three counts of each, lowest first for the code before and then for
this one, in millions: 213.87 and 213.82, 181.86 and 181.89, 252.72
and 252.65, 205.24 and 205.21, 178.76 and 178.76, 172.99 and 173.03.
A `go.mod` file without `replace` lines pays for an empty list, and
one with them for a second reading of each replacement's `go.mod`
file.

The eighth row was timed after `Request::proxy` was built, in turns
with the first case on a noisy machine: the first case took 49.7 ms
here, 50.7 ms with the code before and 75.3 ms with the `go`
command. The eighth case is 206.6 million instructions, what the
fourth costs: the graph is two modules that are not there. The
other seven cost what they did. Three counts of each, lowest first
for the code before and then for this one, in millions: 215.32 and
215.32, 183.07 and 183.06, 258.80 and 258.84, 206.45 and 206.47,
179.94 and 179.97, 174.04 and 174.16, 174.39 and 174.40. The counts
before are higher than the ones of the row above, by 0.4% to 2.2%.
That is `is_clean` of `gopath`, which became a loop over bytes
between the two rows: with the `split` it had before, the code
before counts 214.39, 182.49, 253.22, 205.22, 178.79 and 173.07.
It is no slowdown. Timed alone under the release profile of the
workspace, lowest of five runs, the loop takes 56.1 ns a call on
paths of 97 bytes and 20.4 ns on paths of 36, the `split` 71.6 and
29.1, though the loop runs 30.0 million instructions against 27.0
for the long paths. An instruction count compares two builds of
the same code well, and says little about two ways to write a loop.

The ninth row was timed after main modules older than Go 1.17 were
built, in turns with the first case: the first case took 45.6 ms
here, 46.1 ms with the code before and 65.3 ms with the `go`
command. The ninth case is 222.1 million instructions. The other
eight, without the eighth, cost what they did. Three counts of
each, lowest first for the code before and then for this one, in
millions: 216.57 and 216.73, 184.34 and 184.47, 260.14 and 260.08,
206.44 and 206.50, 179.93 and 180.06, 174.18 and 174.18, 174.40 and
174.49. The search for a package now asks for each import whether
the main module is an old one, which compares two Go versions: that
is the 0.07% of the first case.

`retract`, `tool` and `ignore` lines cost a listing nothing that can
be counted. The first case with a block of each in its `go.mod` file
is 217.38 million instructions, and the first case itself 217.49.
The eight cases above, without the eighth, cost what they did. Three
counts of each, lowest first for the code before and then for this
one, in millions: 217.31 and 217.49, 184.92 and 185.03, 260.78 and
260.58, 206.49 and 206.63, 180.08 and 180.03, 174.18 and 174.13,
174.49 and 174.56, 222.77 and 222.80. A walk asks `Ignores::hides`
for each directory, which answers at once for a module without
`ignore` lines. Timed in turns on a noisy machine, lowest median of
six runs, the first case took 54.7 ms here, 54.0 ms with the code
before and 68.8 ms with the `go` command, and with the three blocks
53.9 ms here and 73.0 ms with the `go` command. A real module with
all three kinds of line, `lazygit` of "Real modules" with its 497
packages, took 112.3 ms here and 205.6 ms with the `go` command,
GOPROXY off and caches warm, and at its peak 12.1 MB here against
53.9 MB.

`exclude` lines cost nothing that can be counted either. The second
case with a block of four such lines, two of them for versions that
its dependencies require, is 185.65 million instructions, and the
second case itself 185.66. The nine cases above, without the
eighth, and the first with the three blocks cost what they did.
Three counts of each, lowest first for the code before and then for
this one, in millions: 218.05 and 218.04, 185.69 and 185.66, 261.28
and 261.51, 206.64 and 206.53, 180.02 and 180.03, 174.05 and 174.08,
174.56 and 174.55, 223.42 and 223.44, 218.12 and 218.10. Timed in
turns, lowest median of six runs, the first case took 47.1 ms here,
48.2 ms with the code before and 62.9 ms with the `go` command. A
real module with `exclude` lines, `compose` of "Real modules" with
its 1,381 packages, took 208.3 ms here and 265.1 ms with the `go`
command, GOPROXY off and caches warm, and at its peak 24.1 MB here
against 91.9 MB. That is a smaller lead than `lazygit` has. A
guess at why, not measured: 1,068 of those packages are in the
module cache, in 184 modules, and the `go` command keeps an index
of every module there.

The other reading of a dependency's `go.mod` file costs nothing
that can be counted. Three counts of each of the nine cases above,
without the eighth, and of the first with the three blocks, lowest
first for the code before and then for this one, in millions: 218.35
and 218.33, 185.95 and 186.03, 261.58 and 261.65, 206.53 and 206.53,
180.03 and 180.02, 174.10 and 174.08, 174.57 and 174.56, 223.83 and
223.77, 218.36 and 218.43. Timed in turns on a noisy machine, lowest median of nine runs, the
second case took 46.1 ms here, 43.4 ms with the code before and
85.1 ms with the `go` command: the timings of one binary were
between 43.4 and 61.4 ms that hour, so the counts are the measure.

Packages in GOPATH cost a module nothing that can be counted, and a
folder without a module half a percent. Three counts of each on
2026-12-12, lowest first for the code before and then for this one,
in millions: the first case 214.53 and 214.59, the third 257.99 and
259.37. Half of that came off by sharing the `src` directories
(`Session::sources`): a copy of them for every lookup made it one
percent. By the counts of each function `list` itself is 0.23%
dearer, and the rest is in `Listing::json`, whose code and output
did not change. A guess at why, not proven: the compiler inlines it
another way. A folder below a `src` directory of a GOPATH with two
entries, whose package imports a package of its own `vendor`
directory, an internal one and packages of both entries, listed as
gopls lists its GOPATH view, with `GO111MODULE=off` and the patterns
`./... builtin`: 141 packages, 164.84 million instructions. The code
before left it to the `go` command. Timed in turns on a quiet
machine, lowest median of six runs, it took 35.6 ms here and 91.6 ms
with the `go` command, caches warm. The medians were between 35.6
and 38.9 ms here and between 91.6 and 99.8 ms there.

This crate starts from nothing each time: it lists every directory and
reads every file whole, and the test files a second time for their
test functions. The `go` command reads its index of GOROOT and its
build cache, and without them takes a second. Most of the time here is
`gobuild` scanning files for their imports and the system reading
them. Reading only the head of a file, and keeping what was scanned
between two listings, are the next steps.

## Differences from Go

- The `go` command lists `CompiledGoFiles` of a package that has an
  error when its build cache remembers the same files from a build
  that worked. Its answer therefore depends on what was built before.
  This crate gives the answer of an empty build cache, which is the
  one that does not change: no compiled files for a package with an
  error or one that needs a package with an error.
- The files the `cgo` tool writes are named `<cgo>`, and the file of a
  program that runs tests is named `<testmain>`. The `go` command
  names them by their place in its build cache, and the place of the
  second follows from every test function of the package.
- `DepsErrors` of one package are in an order of ours. Go sorts them
  by the last import path of each import stack and leaves errors
  with the same one in the order of a map. The recorder sorts both
  sides the same way.
- A path is text with `/`. Windows paths are not done.
- The environment is not read. `Request` and `gobuild::Context` hold
  what GOOS, GOARCH, CGO_ENABLED, `-tags`, GOROOT, GOMODCACHE,
  GO111MODULE, GOWORK and GOPATH would say, and `Toolchain::switches`
  what GOTOOLCHAIN allows. GOFLAGS is taken as not set, so a caller
  whose environment sets it has to run the `go` command, and so does
  one whose GOTOOLCHAIN names another toolchain than this one. A GOWORK that is no absolute path stops
  the `go` command, and a caller must not pass one on. GOSUMDB does
  not matter, because whatever would be downloaded is left to the
  `go` command, and so is a workspace with a file of the module cache
  whose hash no file has. GOPROXY matters for a workspace alone and
  is `Request::proxy`. GONOPROXY, GOPRIVATE and GOINSECURE are not
  read: a caller whose environment sets one passes `Proxy::Servers`.
- A file with hashes that is a directory is left to the `go` command.
  In a workspace the `go` command fails at the first question about a
  hash and then goes on with the files it had read by then
  (`initGoSum` in `cmd/go/internal/modfetch`), so it answers some
  such inputs.
- The `go` command passes over a `go.mod` file directly in its
  directory for temporary files. That directory is taken to be `/tmp`
  here (`TEMP_DIR`), and a module there is left to the `go` command.
- The `cgo` tool can refuse a file, as for `import foo "C"`. The `go`
  command then gives the package the tool's words as its error and
  takes the compiled files from every package that imports it. This
  crate cannot know what the tool would say and lists the package
  with `<cgo>` files and no error. A caller has to run the `go`
  command for a load in which a package outside GOROOT has
  `Compiled::Cgo`. One load of gopls's marker tests is of this kind.
  The same holds for the compilers: Go 1.27 compiles the C, C++ and
  Fortran files of a cgo package for `-compiled`
  (`cgoCompileActor` in `cmd/go/internal/work`), so a file that does
  not compile, or Fortran files on a machine without `gfortran`, give
  the package an error too. The recorder drops such a record.
- The `go` command writes a `.info` file of the module cache again
  when it is not written as it would write it. Nothing is written
  here: such a file is left to the `go` command.
- A module that the walk found a package in and whose `.info` file is
  not in the cache is left to the `go` command, also where the
  listing does not show the module. The `go` command asks the proxy
  for the file in some runs and not in others.
- The `go` command reads a file in a link that names a directory. Here
  any link in a package directory ends the listing with `NeedsGo`.
