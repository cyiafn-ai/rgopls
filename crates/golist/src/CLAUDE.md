# crates/golist/src

One call, `list`, in the order the `go` command works: find the main
modules, turn the patterns into packages, walk the imports once to decide what
every path resolves to, walk them again to read each package and find
what is wrong with it, then do what `go list` does with the result.

The request and its answer:

- `lib.rs` names what the crate exports.
- `requires.rs` is what the `go` command makes of the `require` and
  `exclude` lines of all main modules: `written_requires`, the lines
  it checks against `vendor/modules.txt`; `direct_paths`, the modules
  required directly; `drop_excluded`, which takes from every main
  module the requirements on a version that any of them excludes;
  and `ignored_excluded`, the warning a vendored workspace gives for
  each one that the module's own lines exclude.
- `request.rs` is what a listing is asked for: `Request`,
  `Toolchain` (with `switches`, what GOTOOLCHAIN allows), `ModuleMode`,
  the setting of GO111MODULE, `WorkFile`,
  the setting of GOWORK, and `Proxy`, what GOPROXY leaves to ask.
- `files.rs` is the file system the loader reads through: the trait
  `Files` with `Folder`, `Entry` and `Kind`.
- `disk.rs` is `Disk`, the file system of the machine. An entry that
  is gone between the listing of its directory and the look at it is
  left out. What is at a path is asked of the listing of its parent,
  so the listing of a busy directory such as `/tmp` must not fail for
  a file that came and went.
- `needs.rs` is `NeedsGo`, the reasons to leave a request to the `go`
  command, and `Step`, the result every step of the loader gives.
- `package.rs` is a package as it is listed, `Package`, with its
  errors, and `Loading`, the same package with what only the loader
  needs to know.
- `print.rs` writes a package as `go list -json` does.
- `godebug.rs` is the table of GODEBUG settings of Go 1.27 (`KNOWN`,
  `REMOVED`) and the checks of the `go` command that use it: `check`
  is Go's `CheckGodebug` for one setting, `stops_over` asks it for the
  `godebug` lines of a `go.mod` or `go.work` file, and `build_error`
  is what the build says of the `//go:debug` lines of a package, in
  the words and with the shortened paths of the `go` command.

The steps:

- `list.rs` is `list` and `Listing`: the packages of the command line,
  what the build of `-compiled` adds, and Go's names for the packages
  that are built for a test.
- `order.rs` is Go's order of the packages, `PackageList`, the flags
  that the steps over it keep for each package, and `has_open_cycle`,
  the walk of Go's build that finds an import cycle the `go` command
  would never leave.
- `session.rs` is `Session`, what every step shares: the request,
  what its command line asks for, the main modules and the directories
  read so far. `import`, `import_walked` and `import_named` are Go's
  `ImportDir`: the second as a walk over directories calls it, with
  `go/build` and without import comments, the third over a directory
  that shows only the files of the command line. `sources` has the
  `src` directories of GOROOT and GOPATH, and `missed` the error of
  each package that is nowhere.
- `tree.rs` is `Tree`, the directories read so far. Each is listed once
  and its source files are scanned once, with their import comments
  after `Tree::read_comments`, which `session.rs` calls without a
  module.
- `mains.rs` is `Mains`, the main modules of a listing, and `find`,
  which reads them. `init` decides whether the `go` command works
  with modules at all, with one module or with a workspace: Go's
  `modload.Init`, with its warning for a `go.mod` file in the first
  entry of GOPATH (`gopath_warning`), which `warning_unread` gives
  where the command answers without reading a module. It also
  knows the module the command runs in (`at_cwd`), what the vendor
  directory is to the `go` command (`vendor`), and the import path of a directory among the
  main modules (`dir_import_path`, Go's `DirImportPath`), and the
  warnings of reading the main modules (`warnings`), which `Session`
  takes as its first.
  `excludes` says whether an `exclude` line of any main module names
  a version, and `needs_change` that the file of a module that is
  alone required one, which the `go` command wants changed.
- `gomod.rs` is `Module`, a main module, and `select`, Go's choice of
  toolchain from the `go.mod` or `go.work` file the `go` command works
  with, and reads the `go.mod` file
  of the one above the working directory, with the modules it requires
  (`Root`, which keeps the place of its line, because a workspace
  reads them in the order of the file), its `replace` lines, the
  packages of its `tool` lines (`tools`, which refuses a path as the
  `go` command does), its `ignore` lines and the versions of its
  `exclude` lines (`Requirements`, which `roots` reads from the
  file: `as_written` takes the version of a `require` or `exclude`
  line only where it is written in full, as the version fixer of
  the `go` command leaves it). It reads the file as
  the `go` command reads the one of a main module
  (`gomodfile::File::parse_main`, and for a file with errors a
  second time with `parse_main_lax`, to see whether it is for a
  newer Go) and declines what the module asks
  for that is not done here (`unhandled`). `unplaced` finds a
  required module that the module cache has no place for and no
  `replace` line stands in for.
- `ignore.rs` is `Ignores`, the `ignore` lines of one `go.mod` file
  as Go's `search.IgnorePatterns` holds them, and `hides`, which
  says whether a pattern with `...` passes over a directory of the
  module.
- `replace.rs` is the `replace` lines that put a directory or a
  version of the module cache in the place of a module: `Line`, one
  line as its file has it with its `Replacement`, `lines`,
  Go's `toReplaceMap` for one `go.mod` or `go.work` file (`Written`),
  and `Replacements`, the lines of all main modules and of `go.work`
  with Go's `Replacement` (`of`) and the modules that
  could hold a missing import (`holders`, Go's `highestReplaced`).
  `Target` is what stands in a module's place; `fetch` and `summary`
  in `modules.rs` and `describe` in `modinfo.rs` read a version
  target as the module cache has it, Go's `resolveReplacement`.
  Every reason to leave such lines to the `go` command is found here.
- `work.rs` reads a `go.work` file and the `go.mod` file of every
  module it names, with what each requires and replaces and what its
  own `replace` lines replace: Go's `FindGoWork`, `LoadWorkFile` and
  the half of `loadModFile` for a workspace. It looks for what stops the `go` command first and for
  what is not done here after that.
- `gopathmode.rs` is the listing without modules: what an import
  resolves to (`lookup`, the resolving half of `loadPackageData`), the
  entries of GOPATH (`sources`, and `check_entries` for the ones that
  stop the `go` command as it starts, with modules too), the import
  comment of a directory (`Expected`) and the check for an import path
  that is not clean.
- `gopathfind.rs` is where an import path leads without modules: the
  search of `build.Import` through GOROOT and GOPATH (`find`), the
  `vendor` directories above an importer (`resolve_import_path`, Go's
  `vendoredImportPath`), the `go.mod` file that takes a version out
  of a path (Go's `moduleImportPath` and `goModPath`), and the error
  for a package that is nowhere (`not_found`, `tried_vendor`).
- `gopathmatch.rs` is what the patterns name without modules, Go's
  `ImportPathsQuiet`: the import path of a directory in GOROOT or
  GOPATH (`import_path_of`, Go's `ImportDir` that only finds) and the
  walk over GOROOT and GOPATH for `...`, `all`, `std` and `cmd`
  (`Search`, Go's `MatchPackages`). The walk over the directories of
  a pattern such as `./...` is `walk_dirs` of `roots.rs`.
- `named.rs` is the command line that names Go files: `asked` tells
  it from patterns (`Asked`), `first_walk` is Go's `ImportFromFiles`,
  whose roots are what the files import, and `not_go` is the answer
  for an argument that is no Go file, behind the warnings of the
  start. `COMMAND_LINE` is the import
  path of the package the files make.
- `roots.rs` turns patterns into packages: Go's `MatchDirs` and its
  resolving of a directory to an import path, over every main module
  and, for a directory of the module cache, over the modules the build
  takes (`path_in_cache`). A walk leaves out what the `ignore` lines
  of one main module hide (`Walk::home`, the last main module whose
  directory the pattern starts in).
- `resolve.rs` is the first walk, Go's module loader, and `lookup`,
  which the second walk asks what an import resolves to.
- `locate.rs` finds the package of one import path for the first walk:
  Go's `importFromModules`, over the main modules, the modules that a
  main module which is alone requires and, when none of them has the
  package, the graph. A main module older than Go 1.17 has the graph
  from the start (`graph_first`), and its modules are asked at once.
  For a package that no module has it asks the
  directories of `replace` lines as Go's `queryImport` does
  (`in_replacement`), and else answers `None`: `missing_text` has
  Go's error once the walk is done.
- `importer.rs` is `Chains`, Go's `buildStacks`: the shortest chain of
  imports from the command line to each package, which says what main
  module needs a package that no module has.
- `modules.rs` is `Modules`, what is known of the required modules, and
  the two questions the `go` command asks the module cache: where the
  directory of a module is (`fetch`) and what its `go.mod` file says
  (`summary`). It reads the files with hashes when one is first asked
  for. A module that a directory replaces is that directory, and needs
  no hash. `summary` leaves out every requirement on a version that a
  main module excludes, as Go's `goModSummary` does. `graph` reads the
  graph when it is first needed, and `graph_first` reads it before any
  package for a main module that is alone and older than Go 1.17, where
  any trouble with it stops the `go` command.
- `summary.rs` is `Summary`, what the `go.mod` file of a module that
  is no main module says, read from the module cache (`in_cache`) or
  from a directory that replaces a module (`in_directory`): Go's
  `rawGoModSummary`. `summarise` is the reading itself, with
  `gomodfile::File::parse_lax`, which passes over what only a main
  module may say, and `replace.rs` asks it when a line is read. `absent` says what a file
  that the cache lacks is: a download, or in a workspace whose proxy
  cannot have it `Trouble::Unreachable`, which the `go` command passes
  over.
- `modgraph.rs` reads the graph of all `go.mod` files and selects a
  version of each module: Go's `readModGraph`, with the second
  reading that a workspace gets (`Reading::reload`). The first
  trouble of the graph is found in Go's order: the main modules
  sorted by path, and what a module of a workspace requires in the
  order of its file (`Start::of`). `build_list` and `sorted` give
  the selected modules by path, as Go's `BuildList` has them: a walk
  over them takes the first that matches, so the order counts.
- `tidy.rs` is what comes after the first walk. For one main module
  it decides whether the `go` command would want `go.mod` changed,
  and stops there: Go's `updatePrunedRoots`, and the graph that
  `keepSums` reads. The packages of its `tool` lines count as its
  imports where they are loaded (`in_all`). A requirement on a
  version that the file excludes is such a change
  (`Mains::needs_change`). A main module older than Go 1.17 is held to
  Go's `updateUnprunedRoots` instead: a package may come from a
  module that `go.mod` does not name, and `check_imports` gives a
  package of the main module Go's error for one import from such a
  module and stops over a second. `check_lines` is what the `go`
  command checks of `go.mod` before it reads Go files of the command
  line. For a workspace (`check_workspace`) it reads the
  graph as `keepSums` does, notes which modules the main modules
  import from and gives Go's error for an import from a module that
  only a required module names. `used_twice` is Go's
  `checkMultiplePaths`: one version of the module cache for two
  module paths stops the `go` command.
- `modinfo.rs` is `Required`, what `go list` prints of a required
  module, with what stands in its place as a `Required` too. It
  describes every module the walk found a package in, also
  one that the listing does not show, because the `go` command may:
  see "The read-ahead of the `go` command" in the crate's briefing.
- `sums.rs` is `Sums`, the files with hashes: `go.sum` of one main
  module, or `go.work.sum` with the `go.sum` file of every module of
  a workspace, the hash of a `go.mod` file, and the checks against
  them.
- `modcache.rs` is the layout of the module cache: `Release`, a module
  at a version, where its files are in the cache and below a proxy
  (`proxied`), and the `.info` file.
- `loader.rs` is `Loader`, what the second walk has so far: packages,
  errors, the stack of imports, and Go's ways of giving a package its
  error.
- `load.rs` is the second walk, Go's `loadImport` and `load`, from an
  import (`load_import`) or from the Go files of the command line
  (`load_named`).
- `read.rs` reads the directory of a package for the second walk and
  fills the package in: Go's `loadPackageData` and `copyBuild`.
- `variants.rs` makes the packages that `-test` adds for a package of
  the command line: Go's `TestPackagesAndErrors`.
- `testfuncs.rs` reads a test file whole and refuses a function that
  has the name of a test and not its signature: Go's `loadTestFuncs`.
  It gives every error of the parser, and `variants.rs` shows the
  first by file name, line, column and message as Go's sorted list
  has it, because a `//line` directive names a file.
- `recompile.rs` is `TestSet`, the packages that test one package, and
  Go's `recompileForTest`: the copies of the packages between the
  program that runs the tests and the tested package, and the import
  cycle that the test files can close.
- `fault.rs` is what is wrong with a package before its imports are
  followed: a path Go refuses at sight, a directory that is no package.
- `checks.rs` is what Go decides from a package alone: the imports it
  adds for cgo, and the file names it refuses.
- `linking.rs` is what the linker adds to the imports of a program.
- `vendor.rs` is the vendor directory beside `go.mod` or `go.work`:
  whether the `go` command builds from it (`Vendor`, `find`), what
  `vendor/modules.txt` says (`Vendored`) and Go's check of it against
  the `go.mod` files of the main modules, which also settles the
  versions the build selects (`Vendored::settle`). Where it is used,
  `locate.rs` looks in it and in no module of the cache (`vendored`),
  `modinfo.rs` describes its modules from the file alone, `roots.rs`
  and `tidy.rs` take its build list for the graph and read no other.
- `visible.rs` is who may import a package: `internal` and `vendor`.
- `embed.rs` resolves `//go:embed` patterns to files.

Ports of small Go packages that the steps use:

- `glob.rs` is `path.Match` and `filepath.Glob`. The server uses
  `path.Match` too, as `match_path`, for gopls's GOPRIVATE check.
- `modpath.rs` is `CheckImportPath`, `CheckFilePath` and `CheckPath`
  of `golang.org/x/mod`, and the `go` command's checks of a name it
  would hand to a tool.
- `paths.rs` cuts and compares file paths and import paths.
- `pattern.rs` cleans the patterns of a command line and matches `...`
  (`Matcher`, and `TreeMatcher` for the directories a walk can skip).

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
- The package of Go files on the command line is in no map of import
  paths. Go loads it under the path `.` and names it
  `command-line-arguments` afterwards, so an import of that name is
  another package, which is left to the `go` command. What the package
  is for the rules of `internal` directories is `Loading::named_at`:
  its directory as the main modules name it.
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
- The `go` command prepares the tests of the packages of the command
  line in goroutines (`parallelizablePart` in its `load/test.go`).
  This crate does them one after the other, which is one of the
  orders the `go` command can take, and the only place found where
  the order shows is the one `no_copy_of_a_cycle` in `recompile.rs`
  declines (`NeedsGo::TestCycle`).
- The copy that a package gets for a test follows Go's loop over the
  imports step by step (`swap` in `recompile.rs`): an import of the
  package itself is the copy only where it comes after the import
  that made the copy.
- The build that `-compiled` asks for does not look at the imports of
  a package in an import cycle (`built` in `list.rs`), and stops at a
  package that says it is binary-only before it asks for Go files.
- The module walk keeps Go's order of questions, because the first
  thing that stops the `go` command decides the answer. What stops it
  after `go.mod` is read is one reason, `NeedsGo::Stops`: Go checks
  several things at once and reports whichever fails first.
- Trouble with a module that the `go` command answers with an error of
  a package does not end the walk (`Trouble` in `modules.rs`). A
  module that is not in the cache is noted (`Modules::owe`) and
  declines the listing once the walk and its checks are done, whether
  the error would show or not: the `go` command would download the
  module, and what it finds then is unknown. A line that `go.sum`
  lacks changes nothing but the error, so it declines only where the
  second walk asks for the package (`Refusal::Sums`).
- A directory of the module cache is always read through the module
  index, whatever the times of its files.
- Without modules (`Session::mains` is empty) there is no first
  walk and no graph: `list` hands the patterns to `gopathmatch` and
  the second walk asks `gopathmode::lookup` for every import. Every
  directory is read with `go/build` and its import comments, never
  through the index. `Session::sources` is where packages are looked
  for, the `src` directory of GOROOT and then of each entry of
  GOPATH, and no two of them are inside each other
  (`gopathmode::sources` declines that).
- `Session::main` is the one main module of a listing without a
  `go.work` file. Only the check of `go.mod` after the first walk
  asks for it (`check_requirements` in `tidy.rs`), and a workspace
  must not get there: `resolve.rs` sends it to `check_workspace`.
  Everything else that deals with requirements works for both and
  asks `Mains::single` where one main module has a rule of its own:
  the versions that `go.mod` names are known before the graph is read
  (`Modules::root_version`), a hash is asked for before the module
  cache is looked into (`lacks_sum_first` in `modules.rs`), and the
  modules of `go.mod` are asked for a directory of the cache before
  the graph is (`path_in_cache` in `roots.rs`).
- In a workspace a hash that no file has does not wait for a package
  to show it. `lacks_sum` in `modules.rs` notes it (`Modules::owe`)
  and the listing is left to the `go` command when the walk is done,
  because the `go` command would write `go.work.sum`. A `go.mod` file
  that the `go` command would download is the trouble of a
  workspace's graph wherever it stands (`Graph::read`), since what
  the download brings is unknown.
- `Trouble::Unreachable` is no download. The `go` command fails to
  get the file and goes on, so the graph keeps Go's order for its
  first trouble, `check_workspace` passes over it, and only an import
  that needs the graph and that the second walk asks for owes it
  (`Refusal::Unreachable`, from `locate.rs` to `read.rs`). `absent` in
  `summary.rs` is the one place that tells the two apart, and it
  asks `Request::proxy` for a workspace alone.
- In a workspace the reasons have an order: whatever stops the `go`
  command (`NeedsGo::WorkStops`), in `go.work` or in any module, comes
  before a reason of this crate. The recorder gives a workspace that
  the `go` command stops over that reason, so a reason of ours for
  the same input would be a difference.
- The words of Go's error for a package that no module has depend on
  the whole first walk: the `go` command names the directory of the
  main module that needs the package where that is not the module it
  runs in. `resolve.rs` gives the error after the walk
  (`Graph::refuse_missing`), with one walk of `Chains` for all such
  packages.
- Without modules the `go` command keeps what it read of a directory
  under the path the directory resolves to, and reads ahead of its
  listing in goroutines. Three things it keeps depend on who asked
  first: the `vendor` directories named in the error for a package
  that is nowhere, whether the import comment of the directory
  refuses the path it was asked by, and whether a path whose first
  element is `vendor` is GOROOT's or GOPATH's. `gopathmode` and `gopathfind`
  decline them (`NeedsGo::Lost`, `NeedsGo::ImportComment`,
  `NeedsGo::VendorTwice`) wherever a second asker could get the other
  answer, whatever the order here. For the first, `Session::missed`
  keeps the text of the error per path, and a later asker with
  another text declines. The read-ahead also asks for the imports of
  a package whose loading an error ended before them, or does not,
  and nothing here follows those imports: `check_read_ahead` in
  `load.rs` declines such a package with imports
  (`NeedsGo::ReadAhead`).
- The tests of one package are made whole before those of the next.
  Go reads the test files and makes the copies of several packages at
  the same time. That shows in nothing it prints: each such step
  changes only the packages of its own test.
- The build in `list.rs` asks `build_error` of `godebug.rs`, then
  `needs_tools`, then looks for Go files, as the build of the `go`
  command checks the `//go:debug` lines, then runs SWIG, then looks:
  a package with a wrong line and SWIG files has the error of the
  line, and a package with SWIG files and test files alone that
  another package imports is `NeedsGo::Swig`, not a package with an
  error. A package that is not built, because it has an error from
  loading or nothing that is built imports it, is not asked.
- The table of settings is the toolchain's, so `godebug.rs` answers
  for Go 1.27 alone (`is_known_to`). With another toolchain a
  `godebug` line or a `//go:debug` line of a built package is left to
  the `go` command, wrong or not. `tests/godebug.rs` holds the table
  against Go's own: for a new Go, record `godebugs.tsv` again, change
  the table until the test passes, and change `TABLE_GO`.
- In a workspace the `go` command checks the `godebug` lines of
  `go.work` and passes over those of the modules, wrong or not. The
  lines of a required module's `go.mod` are never checked. A line
  that is fine changes nothing gopls asks for: it would show in
  `DefaultGODEBUG`, which is not among the fields.
- The paths in the error of a `//go:debug` line are shortened as Go's
  `reportCmd` does it, by replacing text and not by reading paths:
  the directory of the package and each one above it becomes its path
  from the working directory where that is shorter, so with the
  working directory `/m/sub` a file `/m/subway/z.go` is `.way/z.go`.

- A `replace` line is declined when its `go.mod` file is read, never
  later: `lines` in `replace.rs` for one file, `Replacements::new`
  for what only all main modules together show. The `go` command
  meets some of these only when it looks a module up or has loaded
  the packages, so it answers listings that are left to it here. The
  recorder knows the same rules from the text of the files, which is
  why they must not depend on the walk.
- The directory of a `replace` line has two names. `Line::written` is
  what the file says, which the `go` command compares and prints for
  one main module, and `Line::dir` is the directory itself. In a
  workspace `go list` prints the directory as seen from `go.work`
  (`Target::shown`).
- The `go.mod` file of a replacement is read as that of a module of
  the module cache is, with `gomodfile::File::parse_lax`
  (`summarise` in `summary.rs`). Where that refuses a file the
  listing is left to the `go` command (`NeedsGo::Replacement`), which
  has an error for the packages of the module. `lines` reads every
  such file for that alone, and `in_directory` reads it again where
  the module is needed: a second reading of a small file, for a
  `Line` that holds nothing but text. A directory without a file that reads is
  `Lines::unread`, and whoever read the main modules declines over it
  where one of them has a `require` line (`read` in `gomod.rs` and in
  `work.rs`). Without such a line no module is in the graph and the
  `go` command reads no `go.mod` file of a replacement, so
  `in_directory` is never asked for one that does not read. What is
  no directory at all is declined at once.

- `has_open_cycle` is asked without modules only. The `go` command
  can lose the error of an import cycle only to the error for a path
  that is not clean, and with modules it refuses such a path before
  it loads the package.
