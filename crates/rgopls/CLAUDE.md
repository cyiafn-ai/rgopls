# crates/rgopls

The language server: the `rgopls` binary that editors start in place of gopls.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes
  text as Go does in error messages, `jsonrpc` is the connection to the
  editor, `json` writes what goes over it, `lsptypes` decodes the
  parameters of a request as gopls does and `protocol` has gopls's
  URIs and positions. `gobuild` judges the build constraints of a file,
  `gomodfile` reads `go.mod` and `go.work` files and `gopath` cleans
  and joins paths, all three for choosing views. `buildconstraint`
  works out the build constraint of a file while only some tags are
  known, which tells a program of one file. `gounicode` splits
  what the `go` command prints at white space as Go does, and
  `gotypes` knows which compilers and processors have sizes of types,
  which a load of packages asks the command for. `golist` lists
  packages in place of `go list` where it answers as the command does.
  `gofmt` prints a Go file for formatting and `godiff` makes the edits
  to the printed text as gopls's diff does. `gocheck` checks the
  types of a package as go/types does, `goconstant` tells the kind of
  the value it gives a constant, `doccomment` writes the
  documentation of a hover as Markdown, `tabwriter` lines up the
  promoted fields of a type in a hover, and `gover` compares the Go
  versions it is checked at, and `gofuzzy` scores completion
  candidates as gopls's fuzzy matcher. `mcp` serves the tools of the
  session over MCP with `-mcp.listen`. For tests only, `recorded`
  compares with what gopls answered, `goregexp` matches the patterns
  of gopls's own tests and `marker` runs gopls's marker tests, and
  `stopwatch` times the benchmark. A dependency from outside the workspace needs
  the project owner's approval.
- `src/` holds the code: a library, and a binary that is a thin shell
  around it.
- `tests/` holds the tests that run the built binary.
- `examples/` holds the benchmarks.
- `passing.txt` lists the marker tests of gopls that rgopls passes. Add
  a name with the change that makes its test pass: the gate fails when
  a listed test fails. `cargo run --release -p marker --example run --
  third_party/gopls/marker/testdata target/release/rgopls` with Go
  1.27 first in `PATH` says which pass.
- `tools/gofixtures/` asks gopls itself. `record.sh` installs gopls
  v0.24.0 and builds a recorder inside a copy of the gopls module,
  because the recorder calls gopls's internal `cmd` and `cache`
  packages: `tools/gofixtures/cmd/rgopls_decide.go`,
  `tools/gofixtures/cache/rgopls_views.go`,
  `tools/gofixtures/cache/rgopls_metadata.go` and
  `tools/gofixtures/cache/rgopls_parse.go` are added to those packages,
  `tools/gofixtures/golang/rgopls_highlight.go` to its `golang` package,
  and `tools/gofixtures/dump/` is the program. `record.sh table` writes the tables in `src/cli/table/`,
  `src/serve/table/`, `src/version/` and `src/views/`, `record.sh seeds` the answers the gate compares
  with, `record.sh all > FILE` the answers for 30,000 more argument
  lists, for `RGOPLS_LINES=FILE cargo test -p rgopls lines_agree`,
  `record.sh sessions > FILE` 12,000 sessions of the gopls binary as a
  server, four in eight with a shell script in place of the `go`
  command (`dump/standin.go`): one with folders that get views
  (`dump/loads.go`) and one with files in such folders
  (`dump/files.go`, with more seeds in `dump/asked.go` and, for
  folders taken away, `dump/taken.go`, and for settings that change
  under views, `dump/retuned.go`, and for open files that get views
  of their own, `dump/regrouped.go`, whose 5,000 random sessions
  `record.sh regrouped > FILE` records alone; `dump/moves.go` makes the random
  sessions in which folders go and come and settings change), and
  one with a command that lists packages (`dump/landedrandom.go`,
  with seeds in `dump/landed.go` and, for packages that are asked
  for again after a change, `dump/reloaded.go`; `record.sh landed > FILE` records
  5,000 such sessions alone), and, with `record.sh folded > FILE`
  alone, 5,000 sessions in which an editor asks for folding ranges
  (`dump/folded.go`, with their seeds), for
  `RGOPLS_SESSIONS=FILE cargo test -p rgopls sessions_agree`,
  and `record.sh settings > FILE` what gopls's `Options.Set` does with
  100,000 sets of settings, for
  `RGOPLS_SETTINGS=FILE cargo test --release -p rgopls settings_agree`.
  `record.sh changes > FILE` records whether gopls takes the settings
  of a folder for changed after 60,000 changes of settings
  (`dump/changes.go`), for
  `RGOPLS_CHANGES=FILE cargo test --release -p rgopls changes_agree`.
  `record.sh views > FILE` records the views gopls chooses for 200,000
  made-up workspaces and `record.sh constraints > FILE` what it keeps
  of 300,000 made-up files, for `RGOPLS_VIEWS=FILE` and
  `RGOPLS_CONSTRAINTS=FILE` with
  `cargo test --release -p rgopls views::tests::agree`.
  `record.sh listed > FILE` records what go/packages' `Load` makes of
  20,000 made-up answers of the `go` command (`dump/listed.go`, with
  the seeds in `dump/listedseeds.go` and the random loads in
  `dump/listedrandom.go`), for
  `RGOPLS_LISTED=FILE cargo test --release -p rgopls listed_agree`.
  `record.sh graphs > FILE` records the package graphs gopls makes of
  20,000 made-up loads, one or two to a graph, and which of their
  packages a made-up view takes for its workspace (`dump/graphs.go`, with
  the seeds in `dump/graphseeds.go` and the random ones in
  `dump/graphrandom.go`; a load whose packages import each other in a
  cycle is built 60 times, because Go walks a map there and one answer
  may show once in eight), for
  `RGOPLS_GRAPHS=FILE cargo test --release -p rgopls graphs_agree`,
  and `record.sh filters > FILE` what gopls's directory filters say of
  100,000 made-up cases, for
  `RGOPLS_FILTERS=FILE cargo test --release -p rgopls filters_agree`.
  `record.sh folding > FILE` records what gopls folds in 30,000 files
  of its own source after random edits (`dump/folding.go`, with the
  seeds in `dump/foldingseeds.go` and the edits in
  `dump/foldingrandom.go`), for
  `RGOPLS_FOLDING=FILE cargo test --release -p rgopls folding_agrees`.
  `record.sh enclosing > FILE` records the paths that
  `astutil.PathEnclosingInterval` finds for ten parts of each of 30,000
  such files, and `record.sh selection > FILE` gopls's selection ranges
  at seven places of each, broken or not (`dump/selection.go`,
  with more seeds in `dump/enclosingseeds.go`), for `RGOPLS_ENCLOSING`
  and `RGOPLS_SELECTION` with
  `cargo test --release -p rgopls enclosing_agrees selection_agrees`.
  `record.sh mended > FILE` records what gopls's repair of broken
  files makes of 30,000 such files (`dump/mended.go`, with its seeds),
  for `RGOPLS_MENDED=FILE cargo test --release -p rgopls mending_agrees`.
  `record.sh selected > FILE` records 5,000 sessions in which an editor
  asks for selection ranges (`dump/selected.go`, with their seeds), for
  `RGOPLS_SESSIONS`, and `record.sh symbolled > FILE` 5,000 in which
  it asks for document symbols (`dump/symbolled.go`), and `record.sh
  formatted > FILE` 5,000 in which it asks for formatting
  (`dump/formatted.go`), and `record.sh typed > FILE` 5,000 with
  packages whose types gopls checks (`dump/typed.go`), and `record.sh
  highlit > FILE` 5,000 in which it asks for highlights
  (`dump/highlit.go`, with their seeds), and `record.sh defined >
  FILE` 5,000 in which it asks for definitions (`dump/defined.go`,
  with their seeds and the files of the folder `defs`), and
  `record.sh referenced > FILE` 5,000 in which it asks for references
  (`dump/referenced.go`, with their seeds and the files of the
  folders `refs` and `far`, which `dump -files DIR` writes for the
  tests of `src/serve`), and `record.sh hovered > FILE` 5,000 in
  which it asks for hovers (`dump/hovered.go`, with their seeds;
  `dump/hoveredexpr.go` has the seeds for expressions,
  `dump/hoveredvar.go` those for variables, `dump/hoveredfield.go`
  those for fields, `dump/hoveredfunc.go` those for functions,
  constants and labels, `dump/hoveredbuiltin.go` those for built-ins,
  `dump/hoveredtype.go` those for types, `dump/hoveredpkg.go` those
  for package clauses, imports and package names, `dump/hoveredcase.go`
  those for the clauses of type switches, `dump/hoveredconst.go` those
  for constant expressions), and `record.sh typedefed > FILE` 5,000 in
  which it asks for type definitions (the random sessions of
  definitions, with the seeds in `dump/typedefed.go`), and `record.sh
  implemented > FILE` 5,000 in which it asks for implementations
  (the same, with a file of interfaces among the texts, and the seeds
  in `dump/implemented.go`), and `record.sh renamed > FILE` 5,000 in
  which it prepares and asks for renamings (the same, with a file of
  every kind of name among the texts, and the seeds in
  `dump/renamed.go`, with those that rename across the packages of
  the folder `refs` in `dump/renamedg.go`, those that rename
  methods in `dump/renamedm.go` and those that rename the packages
  of the folder `moves` in `dump/renamedp.go`), and `record.sh
  actioned > FILE` 5,000 in which it asks for code actions (the
  same, with the text of `dump/actioned.go` among the texts, and the
  seeds there), and `record.sh resolved > FILE` 5,000 in which it
  resolves code actions of random fixes (the same, with the texts of
  `dump/resolved.go` among the texts, and the seeds there, which
  split lines, invert ifs and extract variables at every node), and
  `record.sh executed > FILE` 5,000 in which it runs random fixes
  with `workspace/executeCommand` (the same, with the seeds in
  `dump/executed.go`), and `record.sh referencedm > FILE` 5,000 in
  which it asks for references with files of methods among the texts
  (the seeds in `dump/referenced.go`), and `record.sh tokened >
  FILE` 5,000 in which it asks for semantic tokens of whole files and
  of ranges (the same, with the texts and seeds of `dump/tokened.go`),
  and `record.sh sought > FILE` 5,000 in which it asks for workspace
  symbols with random settings and queries (the same, with the texts
  and seeds of `dump/sought.go`), and `record.sh hinted > FILE` 5,000
  in which it asks for inlay hints with one kind on (the same, with
  the texts and seeds of `dump/hinted.go`),
  and `record.sh filled > FILE` 5,000 in which it asks to fill
  switches (the same, with the texts of `dump/filled.go` among the
  texts, and the seeds there).
  `record.sh highlight > FILE` records what gopls highlights for the
  selections of 3,000 such files, each a package of its own
  (`dump/highlight.go`, with the seeds in `dump/highlightseeds.go`),
  for `RGOPLS_HIGHLIGHT=FILE cargo test --release -p rgopls
  highlight_agrees`.
  `record.sh objectpath > FILE` records the paths that x/tools'
  `objectpath.For` gives the objects of 30,000 such files
  (`dump/objectpath.go`, with the seeds in
  `dump/objectpathseeds.go`), for `RGOPLS_OBJECTPATH=FILE cargo test
  --release -p rgopls objectpath_agrees`.
  `record.sh symbols > FILE` records the document symbols gopls finds
  in 30,000 such files (`dump/symbols.go`), for
  `RGOPLS_SYMBOLS=FILE cargo test --release -p rgopls symbols_agree`.
  `record.sh importfix > FILE` records the edits goimports makes to
  import one package into 30,000 files (`dump/importfixed.go`, with
  its seeds), for `RGOPLS_IMPORTFIX=FILE cargo test --release -p
  rgopls imports_agree`; `record.sh stdlib` writes the manifest of
  the standard library (`dump/stdlib.go`) to
  `src/golang/stdlib/symbols.tsv`.
  `record.sh bench` times gopls on the cases of `examples/views.rs`,
  go/packages and gopls's package graph on those of
  `examples/load.rs`, and gopls's folding ranges on those of
  `examples/folding.rs`.
  It needs the `go` command and the module proxy, and nothing in the
  gate runs it.

Compatibility is the product. Behaviour that an editor or a user can observe
(command-line flags, LSP requests and responses, settings, exit codes) follows
gopls, and a deliberate difference is written down in the `CLAUDE.md` of the
directory that implements it.
