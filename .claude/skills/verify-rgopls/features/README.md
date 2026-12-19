# rgopls verification map

The source for verifying what users of rgopls can observe. Read this index
before driving anything, then use the matching feature file as the recipe.

## Baseline preconditions

- A run started with `control.sh start`, and `control.sh doctor` passing.
- `C` holds the path of `control.sh` and `RUN` the run name, as in the
  "Launch" section of the skill.
- Every recipe starts from branch `work` with a clean tree. A recipe that
  changes files restores them with `git reset --hard` and `git clean -fd`
  before it ends.
- `start` leaves the hooks uninstalled. The full gate and git hooks recipes
  install them, and they stay installed for the rest of the run.
- Never drive a checkout or a sandbox that this run did not start.

## Driving conventions

- Commands are literal. Run them in the order given.
- Every command a recipe judges goes through `control.sh capture`, with a
  label that starts with the feature's file name.
- Setup that only edits sandbox files uses the path from `control.sh sandbox`.

## Proof and skip reporting

- Proof is the transcript: command, exit code, stdout, stderr.
- A change of state needs a second, read-only capture that shows the state.
- Report an entry point you could not drive, with the command you tried and
  what was missing. It is not verified through another entry point.

## Feature entry contract

Each feature file has an H1 title and one paragraph that says what the
feature is, then four H2 sections in this order:

1. `Sub-features`
2. `How to get to it (user POV)`
3. `Driving it with control.sh`, which starts with "Preconditions:"
4. `Gotchas`

Implementation details stay out of the map. They live in the `CLAUDE.md`
files beside the code.

## Features

- [Command line](./command-line.md): the commands, flags, help and errors
  of the `rgopls` binary and its exit codes, in the debug and release
  builds, and the `version` command compared with gopls.
- [Language server](./language-server.md): a session over the standard
  streams from `initialize` to `exit`, the refusals, the exit codes, and
  the same sessions played to gopls.
- [Files and folders](./documents.md): what an editor tells of its
  folders and files, folders that come and go, the diagnostics of a
  file no view holds, the `go` command asked about a folder, the view
  a folder gets and its first load of packages, what the `go` command
  lists read as gopls reads it, the loads rgopls lists itself with a
  real Go 1.27, the packages a view keeps of a load
  and where rgopls says that it checks no types, the packages a
  change makes stale asked for again, a file opened,
  changed, saved and closed in such a folder, a folder with a view
  that goes and comes back, settings that change under a view, a
  view made for an open file its folder's view does not build, and
  the same sessions
  played to a gopls without a `go` command or with one that fails.
- [Folding ranges](./folding-ranges.md): `textDocument/foldingRange`
  for files that are open and files on disk, for editors that fold
  any text and those that fold whole lines, the answers that are
  `null` and the errors, a file on disk that changes without a word
  from the editor, and the same sessions played to gopls.
- [Selection ranges](./selection-ranges.md):
  `textDocument/selectionRange` for open files and files on disk,
  positions in UTF-16 and outside the file, files of other kinds, files
  with syntax errors, and the same session played
  to gopls.
- [Document symbols](./document-symbols.md):
  `textDocument/documentSymbol` as a tree and as a flat list, for open
  files and files on disk, broken files, files of other kinds and files
  that cannot be read, and the same sessions played to gopls.
- [Formatting](./formatting.md): `textDocument/formatting` for Go,
  `go.mod` and `go.work` files, open and on disk, broken files, files
  of other kinds and files that cannot be read, and the same session
  played to gopls.
- [Type errors](./type-errors.md): the diagnostics of the type
  checker for the packages of a folder, on disk and as the editor
  changes a file, with codes, tags and related places, syntax errors,
  generic types and aliases with their instances, generic functions
  and their calls, methods of generic types, generic methods,
  the packages rgopls does not check yet, and the same sessions played to gopls.
- [Highlights](./highlights.md): `textDocument/documentHighlight`
  on names, keywords, import paths and format verbs, with a position
  or a range, the answers that are `null` and the errors, the
  packages rgopls does not check yet, and the same sessions played
  to gopls.
- [Definitions](./definitions.md): `textDocument/definition` on
  names, import paths, the package name, built-ins, `return`,
  `break`, `continue` and functions in assembly, with a position or
  a range, the errors, the packages rgopls does not check yet, and
  the same sessions played to gopls; and
  `textDocument/typeDefinition` on names and expressions of every
  kind of type, with its errors; and `textDocument/implementation` on
  types, methods, `func` tokens and dynamic calls, with its errors;
  and `textDocument/prepareRename` and `textDocument/rename` of names
  inside a package, with conflicts, package clauses and refusals;
  `textDocument/codeAction` with the kinds it offers and those
  it refuses, fill switch with its edits among them; and `codeAction/resolve` with the edits of split and
  joined lines, an inverted `if` and extracted variables, and
  `workspace/executeCommand` with those fixes, which asks the editor
  to apply the edits, and `gopls.lsp` with `command/resolve`.
- [References](./references.md): `textDocument/references` on names
  of the file, of its package and of an imported package, on the
  name of an import and on the package name, with the declarations
  or without, on methods through the interfaces they implement, the
  errors, and the same sessions played to gopls.
- [Semantic tokens](./semantic-tokens.md):
  `textDocument/semanticTokens/full` and `/range` for open files and
  files on disk, the legend an editor gives, the setting that turns
  them off, files of other kinds, and the same sessions played to
  gopls.
- [Workspace symbols](./workspace-symbols.md): `workspace/symbol`
  with each matcher form, the qualified names of the `Dynamic` style,
  the empty query and no match, and the same session played to gopls.
- [Inlay hints](./inlay-hints.md): `textDocument/inlayHint` with one
  kind on, of a whole file, of a range, of a `go.mod` file and past
  the end, and the same session played to gopls.
- [MCP server](./mcp.md): `-mcp.listen`, the transport and the
  protocol with their refusals, the tools a session offers and the
  checks of arguments, `go_workspace` and `go_search`, compared with
  gopls's answers.
- [Hover](./hover.md): `textDocument/hover` on `return`, on an
  expression that is no name, a constant expression, a type-switch
  clause and on a variable, a field, a function,
  a method, a constant, a label, a type, a built-in or a package,
  with a
  position or a range, in each format and with each detail an editor
  asks for, the answers that are `null` and the errors, what rgopls
  does not show yet, and the same sessions played to gopls.
- [Completion](./completion.md): `textDocument/completion` after a
  prefix, after a dot and at the start of a statement in an editor
  that takes snippets, label details and Markdown, the positions and
  files without items, what rgopls refuses by name, and the same
  session played to gopls.
- [Static checks](./static-checks.md): `cargo xtask guard` on a clean tree and
  on a tree with one planted violation per check.
- [Full gate](./full-gate.md): `cargo xtask check`, the hooks-installed rule,
  a failure at each cargo step, and Go 1.27 first in `PATH` for the listed
  marker tests.
- [Git hooks](./git-hooks.md): `git commit` and `git push` with the hooks
  installed, on `work` and on `main`.
- [Marker runner](./marker-runner.md): the command that runs gopls's marker
  tests against rgopls or a reference gopls, its report and exit codes,
  and the test that holds rgopls to the list of the tests it passes.

## Not mapped

- What a language server answers about Go code beyond folding ranges,
  selection ranges, document symbols, formatting, highlights,
  definitions, references, hovers, completions, semantic tokens,
  workspace symbols and the errors of types: what gopls's analyzers find and the rest.
  rgopls refuses those methods for now, and the language server
  feature shows the refusal.
- The `gate` workflow on GitHub. It runs `cargo xtask check`, which the full
  gate feature covers; its proof is the check run on the pull request.
