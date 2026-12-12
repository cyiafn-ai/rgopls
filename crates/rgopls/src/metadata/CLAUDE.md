# crates/rgopls/src/metadata

The packages of a view as gopls keeps them between loads: what
`Snapshot.load` (`internal/cache/load.go`) makes of the packages that
`packages.Load` returned, with `buildMetadata`, and the graph they go
into (`internal/cache/metadata`). Nothing here runs a command or reads
a file. The server calls it when a load lands, from the module
`packages` of `crate::serve`.

- `mod.rs` names what the module gives.
- `names.rs` is `Id`, `PkgPath`, `ImportPath` and `Uri`: the names a
  package goes by, each a type of its own over a shared text.
- `package.rs` is `Package`, gopls's `metadata.Package`, with its
  `Import`s, and `of_arguments`. `Package::plain` is a package with
  files and nothing else, for the tests of this crate.
- `build.rs` is `build`: the packages of a load that go into the
  graph, the file of `builtin`, the errors that end a load, and the
  packages gopls logs with the setting `verboseOutput` (`told`).
- `shared.rs` is `Shared`, which keeps once what many packages of a
  load name: a text, the URI of a file, a module.
- `graph.rs` is `Graph`, the packages with the three ways to find
  them, `files`, every file with a package, and `with` and `without`,
  which give a new graph.
- `index.rs` is `Index`, a table from a name to places among the
  packages, and `Pairs`, which makes one.
- `cycles.rs` is `break_rings`, which takes the imports that close a
  ring from the packages that come into a graph.
- `workspace.rs` is `workspace_packages`: which packages of a graph
  are the user's own in a view, by its `Bounds`.
- `replay.rs` builds the graphs of `graphs.tsv` and compares them with
  those of gopls. With `RGOPLS_GRAPHS=FILE` it does the same for the
  graphs `record.sh graphs` wrote. It is for Unix.
- `graphs.tsv` is 130 records. A record is a line about the view (unit
  separators between whether the load is of a standalone file, the
  folder, the module cache, the directory filters, the queries for
  whole modules with their modules, which packages go between the
  loads, whether the packages of the second load take the places of
  those the graph has, the type of the view, whether its setting
  `expandWorkspaceToModule` is off, the `go.mod` files of its modules,
  the files that exist and the files that are open), then one or two
  loads as in `load/listed.tsv` with a line of
  a record separator between, and after a tab the answer: for each load
  `L` and the error of the load, or a line `B` with the file of
  `builtin` and then `E` with an error, `M` with the error about
  modules and each module with its errors, or `ok`, and behind each step the graph: `G`, a line `P`
  for each package, `I` for each ID that is imported, `W` for each
  package path and `F` for each file, with their packages, and a line
  `S` with the workspace packages, each with the path gopls loads it
  by. A record
  with two answers has both, with a line `or` between.

## What gopls does, and this copies

- The packages that were asked for are looked at in turn. A module
  whose path holds `command-line-arguments` ends the load: `load
  failed: module name in <go.mod> contains "command-line-arguments",
  which is disallowed`. A package whose path is a query for a whole
  module (`<dir>/...`) stands for a module that the `go` command could
  not load: it is left out, and its errors, if it has any, are kept
  under the module, the last ones counting. A package without Go files
  and without files for the compiler is left out. The package `builtin`
  gives its one file and is left out, and with another number of Go
  files ends the load: `only expected 1 file for builtin, got <n>`.
  Left out too: a package built for the test of `builtin`, the program
  the `go` command writes to run tests (`isTestMain`), and a package
  all of whose Go files the filter of the view leaves out.
- The load of a file that is a program of its own takes the package
  `command-line-arguments` alone, and only if the compiler gets a file
  of it. Another package that is neither built for a test nor has an
  ID that ends in `.test` is `go/packages returned unexpected package
  <%q> for standalone file`, and no such package at all is `go/packages
  failed to return non-test standalone package`.
- No package left to look at is `packages.Load error: no packages
  returned`. The errors of modules are the error of the load after the
  packages went into the graph: `<n> modules have errors:` and a line
  `<tab><module>:<first message>` for each, in the order of the paths.
- Each package that is kept is made with all it imports
  (`buildMetadata`). A package whose ID holds `command-line-arguments`
  gets the path of its file behind its ID and its package path, so
  that a session can have many: the one Go file, or without a Go file
  the first file that build constraints leave out. With several Go
  files, or with no file, it is not made. Of two that come to one ID
  the first is made, and what the other imports is not looked at.
- An import whose package has no file for the compiler is missing,
  unless the path is `unsafe`: the `go` command makes such a package
  up for a path it cannot find. go/packages leaves out what a package
  imports of itself, but a package of files can import the package
  that has the ID it gets with its file behind it: gopls takes that
  for an import of itself, leaves it out and does not make that
  package. An import of a package that is not made, that went by
  another ID or that has no name is missing too, but that package is
  made all the same. Of two imports of one package path one counts.
- Only a package that was asked for can be marked as made for a
  standalone file.
- A graph never changes. `with` and `without` give a new one
  (`Graph.Update`), with all three tables made anew (`newGraph`):
  the packages that import an ID, the packages of a package path (those
  not built for a test first, then fewer files for the compiler, then
  by ID), and the packages of a file (its Go files, the files the
  compiler gets and its assembly; packages of files named on a command
  line only where no other package has the file, and then the first
  one alone).
- Two loads can come to a ring of imports between them, which one
  load never lists. The packages that come lose their imports of every
  package in their ring (`breakImportCycles`), and get the error
  `detected import cycle` if they have none. A package that was there
  before is never changed.

- The workspace packages of a graph (`computeWorkspacePackagesLocked`)
  are the packages gopls diagnoses after every change. A package with
  an open Go file, or an open file for the compiler, is one. Else it
  needs a file that is not below a directory `vendor` and that the
  filters keep. In a view without modules (`GOPATH`, a directory on
  its own, a driver), or with `expandWorkspaceToModule` off, one such
  file is in the folder. In a view of modules the `go.mod` file of
  its module is one of the view's. For a package without a module,
  as the `go` command lists its own tree, that is the `go.mod` file
  nearest to the first file the compiler gets, and without any the
  package is not one. A module without a `go.mod` file has the empty
  URI, which a view can hold.
- A package of files named on a command line is a workspace package
  only when it was loaded as a program of its own, has an open file,
  and some file of it has no other package.
- A package made for a test counts under the path of the package it
  tests, when it is that package or its `_test` package. A package
  made anew for the test of another is never one.

## Decisions

- A graph keeps its packages in one list in the order of the IDs, and
  a package is found by halving that list. The three tables hold
  places in the list. A table is one map from the name to a number and
  two lists for all names together, so a graph of any size is nine
  blocks of memory besides its packages, and dropping it frees as
  many. With a list for each name, making a graph of 200 packages and
  dropping the one before took 1.5 million instructions. It takes 0.9.
- The maps hash with `gotypes::BuildMix`. The names are paths of the
  user's own module, so no one gains by making them collide.
- A package of the graph shares what other packages hold too: the text
  of an ID is the same memory in every package that imports it, the
  URI of a file in every package that has the file, and the module in
  all its packages. `build` finds them by where a package stands in the
  load and by the path of a file, not by hashing the text it would make.
- The search for rings is Tarjan's, without recursion, and starts only
  from the packages that come: a graph has no ring, so every new ring
  has one of them.
- `workspace_packages` asks the graph for the packages of each open
  file and does not ask of every file of every package whether it is
  open: an editor has few files open and a graph has thousands. The
  graph gives every package of a file but those of files named on a
  command line, which are few and are asked file by file. For a
  package without an open file the first file that counts ends the
  look, unless a file must be in the folder. With three files open
  the choice among 200 packages of five files took 38 microseconds
  the plain way and takes 15.

## Differences from gopls

- Go walks the imports of a package in the order of a map. Of two
  imports with one package path gopls keeps whichever comes last, a
  different one from run to run. Here it is the one with the later
  import path.
- The same goes for two packages of files named on a command line
  that come to one ID in the graph, which takes IDs the `go` command
  never prints: gopls keeps the one it meets first. The packages that
  were asked for are met in the same order here, each with all it
  imports before the next, but behind one of them the order here is
  fixed and gopls's is not.
- `Graph::with` puts a package in place of one the graph has, as
  `Graph.Update` does. gopls's load never asks that: it only brings
  packages whose IDs the graph lacks. The recorder asks it of gopls's
  graph for the records whose second load replaces.
- gopls checks that a load of a standalone file lists the package
  `command-line-arguments` once (`go/packages returned multiple
  standalone packages`). `load::list` gives each ID once, so the check
  is not here.
- gopls reports a bug (`bug.Reportf`) for a package that imports
  itself without an error and for a ring it finds in a graph before it
  changes it. Nothing is reported here.

## Proof

20,128 recorded graphs, each with the workspace packages of a
made-up view after every step, and 100,049 recorded filter cases
agree with gopls v0.24.0, besides the seeds. A third of the random graphs come
from loads against a `go` command without a module in the folder, so
that a query keeps its path and the errors of modules show, a fifth
are two loads of the same packages in two orders, which close rings,
and a second load replaces in a quarter of those that have one.

109 deliberate breaks of `build.rs`, `graph.rs`, `index.rs`,
`cycles.rs`, `shared.rs` and the filters: the seeds catch 106. The
three that are left change no answer. The later of two imports of one
package path counts or the earlier: gopls gives either. The search for
rings starts from the packages that come or from all: that is speed
alone. A standalone file counts when the compiler gets a file of it or
when it has a Go file: go/packages gives every package with Go files
some for the compiler, but for `unsafe`. 38 more breaks of
`workspace.rs`: the seeds catch all, five of them since a seed was
written for each.

A load whose packages import each other in a cycle has several
answers: go/packages walks a Go map there and drops the import it
meets last, and one of the answers may show once in eight loads. The
recorder builds such a graph 60 times and the record holds every
answer it saw. Before it did, one of 20,126 records differed, for
holding one answer only.

Random graphs reach the errors of modules, rings between two loads
and a package in place of another only because the generator aims at
them. What the seeds miss shows when the code is broken on purpose,
not when more records of the same kind agree.

The recorder runs in the directory above that of the loads and the
tests elsewhere, so a file without a directory has another name
here. The replay puts the lines of the files in the order they have
for the recorder.
