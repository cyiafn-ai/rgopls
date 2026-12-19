# crates/rgopls/src/serve/tests

- `mod.rs` declares the test modules.
- `sessions.rs` plays whole sessions to `run` over channels and compares
  what comes back with gopls (`answer`), and does so with a file of
  12,000 recorded sessions when `RGOPLS_SESSIONS` names one. A
  session that gets too few messages after a step is given up, so a
  server that says nothing fails the test in seconds. `Session` is
  the server and the editor's ends of it, which the other tests here
  use too.
- `seeds.rs` does the same in the gate with the seed sessions:
  `sessions.tsv`, `settings.tsv`, `progress.tsv`, `documents.tsv`,
  `folders.tsv`, `goenv.tsv`, `loads.tsv`, `kept.tsv`, `files.tsv`,
  `asked.tsv`, `taken.tsv`, `retuned.tsv`, `landed.tsv`,
  `reloaded.tsv`, `folded.tsv`, `selected.tsv`, `symbolled.tsv`,
  `formatted.tsv`, `typed.tsv`, `highlit.tsv`, `defined.tsv`,
  `referenced.tsv`, `swept.tsv` and `sweptlib.tsv`, eight sessions
  at a time. It also tests the answers that say
  something is not built by changing a seed: formatting with gofumpt,
  and highlights in an assembly file, a template, a package with a
  receiver with type arguments, a package the `go` command lists with an error
  and a file whose repair does not end; and definitions in such
  files and packages, on a linkname line, an embed line and a
  comment with a bracket, at an import of a package with a file
  without a package clause, of a built-in without the package
  `builtin`, and of the method of `error` where the file of the
  built-ins has none; and references in assembly, template and
  `go.mod` files, to a method, to a name of a package scope where a
  package to search has assembly files, where a package to search is
  not checked, and in a file whose repair does not end. And it tests
  that a package to search is left unchecked when no file of it
  holds the name asked about.
- `hovered.rs` does the same with `hovered.tsv`,
  `hoveredexpr.tsv`, `hoveredvar.tsv`, `hoveredfield.tsv`,
  `hoveredfunc.tsv`, `hoveredbuiltin.tsv`, `hoveredtype.tsv`,
  `hoveredpkg.tsv`, `hoveredcase.tsv` and `hoveredconst.tsv`, the seeds in which an editor asks for hovers,
  and tests each answer that says a hover is not built by changing a
  seed.
- `typedefs.rs` does the same with `typedefed.tsv`, the seeds in
  which an editor asks for type definitions.
- `regroups.rs` does the same with `regrouped.tsv`, the seeds in
  which open files make gopls want views of their own.
- `implementations.rs` does the same with `implemented.tsv` and
  `implacross.tsv`, the seeds in which an editor asks for
  implementations, in one package and across two.
- `methodrefs.rs` does the same with `referencedm.tsv`,
  `referencedma.tsv` and `referencedml.tsv`, the seeds in which an
  editor asks for references among the methods of those files of
  implementations, and counts the refusals of objects of a package
  with an assembly file.
- `tokened.rs` does the same with `tokened.tsv` and `tokenedt.tsv`,
  the seeds in which an editor asks for semantic tokens, and counts
  the refusal of the file of package `unsafe`.
- `sought.rs` does the same with `sought.tsv`, `soughtc.tsv`,
  `soughtq.tsv`, `soughtf.tsv` and `soughtx.tsv`, the seeds in which
  an editor asks for workspace symbols.
- `hinted.rs` does the same with `hinted.tsv`, `hinteda.tsv`,
  `hintedb.tsv`, `hintedc.tsv` and `hintedx.tsv`, the seeds in which
  an editor asks for inlay hints.
- `renames.rs` does the same with `renamed.tsv`, `renamedto.tsv`,
  `renamedx.tsv` and `renamedd.tsv`, the seeds in which an editor
  prepares and asks for renamings, and `renamedg.tsv`,
  `renamedgx.tsv` and `renamedgu.tsv`, those that rename names of
  the folder `refs` that other packages name, `renamedp.tsv`, those
  that rename the packages of the folder `moves`, where an answer may
  instead be a refusal by name of what is not built, and asserts how
  many such refusals there are. The use and the package that gopls's
  conflict `would make it unexported` names come from Go maps, so
  both are left out of the comparison.
- `actions.rs` does the same with `actioned.tsv`, `actionedn.tsv`
  and `actionedt.tsv`, the seeds in which an editor asks for code
  actions: the first at the ranges of `d.go` with several editors,
  the other two at every node and every token of `e.go` for the
  kind `refactor`. It pins how many refusals of each unbuilt
  producer there are. It also replays `resolved.tsv`, the rules of
  `codeAction/resolve`, and `resolvedn.tsv`, split lines, joined
  lines and inverted conditions at every node of the recorder's
  `resolveKinds`, and `resolvedx.tsv`, `resolvedxa.tsv` and `resolvedxb.tsv`, extract
  variable and extract every occurrence at every node of its
  `extractKinds`, and `executed.tsv`, the rules of
  `workspace/executeCommand`, `gopls.lsp` and `command/resolve`, and
  `executedn.tsv`, `executedx.tsv` and `executedxa.tsv`, the same
  fixes at every node run as commands whose edits gopls answers,
  and `fillednodes.tsv`, fill switch at every node of the recorder's
  `fillKinds`, and `filled.tsv` and `filledv.tsv`, at each switch of
  its variants, which import `fmt` in each way x/tools' `AddImport`
  tells apart.
  gopls publishes the diagnostics of a reload that a request makes
  either with the answer or later: a recording of `filled.tsv` that
  rgopls replays has them later.
- `completions.rs` does the same with `completed.tsv`,
  `completeds.tsv`, `completedr.tsv`, `completedl.tsv` and
  `completedp.tsv`, the seeds in which an editor asks for
  completions: at every twelfth token of `d.go` but its imports, one
  file per editor, and at three names of `e.go` with each setting
  that changes a completion; `completedu.tsv` at the starts of names
  of packages the file does not import, and `completedm.tsv` after
  such a name and a dot. It pins how many refusals of each
  unbuilt kind there are, and tests the refusals of import paths,
  comments, package names and postfix snippets by changing a seed.
- `refused.rs` is what those tests share: the frames of an answer,
  whether a frame is rgopls's refusal by name, and `compared`, which
  replays seeds and counts the refusals by their words.
- `places.rs` makes the directory a session finds at `$DIR`, with the
  files the recorder's `furnish` gives it, and writes the names
  `$DIR` and `$HOME` for the paths. `stand_in` writes the `go`
  command of a session.
- `defs.rs` holds the files of the folder `defs` of that directory,
  in which definitions are asked for. The second file of the library
  and the second assembly file are listed in one session.
- `refs.rs` holds the files of the folders `refs` and `far` of that
  directory, in which references are asked for. It includes them
  from `folders/`, which the recorder writes (`dump -files`, part of
  `record.sh seeds`), so their text is kept once.
- `moves.rs` holds the files of the folder `moves`, in which
  packages are renamed, included from `folders/` the same way.
- `folders/` is those files: the module `example.com/refs` with a
  library, its test files inside and outside the package, a package
  between, a package on top that reaches the library only through
  the one between, a root package of two files, a package with a
  type parameter, which rgopls does not check and the `go` command
  of the recorded sessions does not list: a test lists it in place
  of another package; a type with a parameter and a package that
  uses two instances of it, listed in one session; and the module
  `far.example` beside it, which the workspace does not hold; and
  the module `example.com/moves`, whose packages the seeds rename.
- `unrecorded.rs` tests what the recorder cannot record of a session:
  requests that pile up behind one that waits for the editor, one of
  them cancelled before its turn, the parameters gopls dies of, a
  closed output, what follows `exit`, that the threads end with the
  input, that broken input decides the exit code also while a
  request waits for the editor, and that the files of a session take
  an edit past the end of a text, which no range gives.
- `views.rs` tests what no recording holds of folders: how the `go`
  command is looked for in `PATH`, with directories it makes for the
  purpose, that the work on a folder ends well once the command has
  told its Go environment, and the order in which folders without a
  view are listed. With a command that answers it also tests what the
  server says it has not built, which gopls cannot be asked about:
  template files in a folder, a view for an open file, a saved file
  with the setting
  `workspaceFiles`, and a `go.work` file that names a whole path,
  which no file of a recording can. It is for Unix, where a file has
  mode bits.
- `slow.rs` tests what only time shows, with the same command: an
  editor that is slow to make the token for the error of a load, a
  request or a later diagnosis that finds the token made before the
  diagnosis that asked does, a folder that goes while its view waits
  to be diagnosed, and the first diagnosis of a view made while a
  file is open, which is given up when the session ends, the folder
  goes or the file changes before the token is there.
- `renewed.rs` tests settings that change in a session with views
  where no recording can be compared: two folders, whose views gopls
  loads at once, and what the server says it has not built.
- `unbuilt.rs` tests what the server says it has not built of the
  packages of a view, with a `go` command that lists some: where
  gopls checks types that are not checked here (its packages import
  `C`, which the checker declines), the selection ranges of a file that gopls's
  repair changes ten times, and the document symbols of a template
  with an action. Its command and its editor's steps
  also serve `stale.rs`.
- `stale.rs` tests, rule by rule, which changes make packages stale
  and what the `go` command is then asked to list again, with a
  diagnosis at once and with one that follows the look at the
  changed file, and that the view no longer works on a package that
  does not come back.
- `checked.rs` tests the rules of the types of a view's packages
  with the same command: a package that checks is told its errors
  and nothing is said of what is not built, a package the `go`
  command found fault with, or one below it, is said to be
  unchecked, tidying is said only where `go mod tidy` may change
  something, and a file that changes on disk is checked again.
- `sessions.tsv` is what gopls does in the seed sessions of the
  recorder that are about the session itself: its lifecycle, parameters
  that do not fit, and editors that announce different things.
- `settings.tsv` is the same for the seed sessions about settings: those
  an editor sends with `initialize`, and those gopls asks for when they
  change.
- `progress.tsv` is the same for the seed sessions about work-done
  progress.
- `documents.tsv` is the same for the seed sessions about the files an
  editor opens, changes, saves and closes and those that change on
  disk, `folders.tsv` for those about the folders it names, and
  `goenv.tsv` for those with a `go` command that fails to tell the Go
  environment of a folder, and `loads.tsv` for those with one that
  tells it, so that folders get views, and then fails to list
  packages or lists none. `kept.tsv` has more of those: each release
  of Go the user is warned of, workspace files with more than one
  thing wrong, folders gopls takes for added, registrations that
  follow one another. `files.tsv` is for the files an editor opens,
  changes, saves and closes in a session with views, and `asked.tsv`
  for what the `go` command is then asked about a file and when it is
  asked for everything anew: programs of one file, the sums of a
  module, `vendor/modules.txt`, a diagnosis that waits for an hour
  and is given up, a view that is asked anew before the next change
  is taken, files that a list leaves out. `taken.tsv` is for folders
  with views that the editor takes away, and for views that are made
  while files are open, and `retuned.tsv` for settings that change
  while folders have views. `regrouped.tsv` is for open files that
  make gopls want views of their own in the folder `moves`: a file
  for another system, a module inside the folder's, settings that
  change while such a view is there. `landed.tsv` is for a `go` command that
  lists packages: what gopls logs of such a load, what it tells the
  files no package has, loads that end with an error after the list,
  and programs of one file. `reloaded.tsv` is for packages that a
  change makes stale and that gopls asks for again: one with an
  error, one that lacks an import, those that import a package, test
  packages, files beside a package's, the sums of a module that are
  saved, closed or opened as the disk holds them, a file that comes
  back, a file outside the folder, a folder without a module.
  `folded.tsv` is for `textDocument/foldingRange`: without a view,
  of files on disk and open files, of files that are no Go files or
  cannot be read, for an editor that folds whole lines, and for a
  file outside the folders, which the first view that loaded a
  package of it answers for, under a URI that is no clean path, of a
  file below a folder of one directory, of a file whose only package
  the `go` command made up, and of a file that is opened after it
  was asked about. `selected.tsv` is for
  `textDocument/selectionRange`: without a view, of a file on disk
  at places in it, outside it and at none, of files of every kind,
  templates by the setting, open files with characters of two UTF-16
  units and carriage returns, and places so deep that gopls answers
  nothing. `symbolled.tsv` is for `textDocument/documentSymbol`:
  without a view, as a tree, as a flat list and for an editor that
  says neither, of files of every kind and files that cannot be read,
  templates by the setting, broken files, files opened in other
  languages, and open files after changes. `formatted.tsv` is for
  `textDocument/formatting`: without a view, Go files clean, messy,
  broken and without a package clause, a `go.mod` on disk with a byte
  that is not UTF-8, `go.mod` and `go.work` files open and broken,
  files of other kinds and that cannot be read, and gofumpt on a
  broken file. `typed.tsv` is for the errors of types, in a
  folder whose packages the `go` command lists: files on disk and
  open, loudly and with a delay of none, of an hour and on save
  only, errors of every shape for an editor with and without related
  information, characters of two UTF-16 units and a `//line`
  comment, the setting `linkTarget`, files that do not parse beside
  ones that do, a package that changes and the one that imports
  it, a file of another package name, a package internal to
  another module, `unsafe`, a package made for a test, a module
  of an older Go, a newer one and none, a `go` command of an older
  release, an import that nothing uses, and a package in a directory
  `testdata`. `highlit.tsv` is for `textDocument/documentHighlight`,
  in the same folder: without a view, files on disk and open, gopls's
  range beside the position, places outside the file, files of other
  kinds, files that are not there and files without a package, a
  package made for a test, where a file of both is asked about in
  the package itself, the package of the tests outside a package,
  files that do not parse, right after a
  change with the whole diagnosis an hour off, a file of another
  package name, a change in an imported package, characters of two
  UTF-16 units, and each of the eight texts of the highlight rules at
  places an editor may ask about. The highlights of an answer are in
  the order of the text: the recorder sorts gopls's. `defined.tsv`
  is for `textDocument/definition`, in the folder `defs`, whose
  packages the `go` command lists with files that stand for Go's
  `builtin.go` and `unsafe.go`: without a view, files on disk and
  open, gopls's range beside the position, places outside the file,
  files of other kinds and without a package, a package made for a
  test, files that do not parse, right after a change to the file
  asked about and to the file the definition is in, an import the
  `go` command did not list, characters of two UTF-16 units, the
  files of the built-ins open with other texts, every token of
  the package and of its library, in sessions of at most 100
  requests because gopls logs a refresh of its imports cache 30
  seconds into a session, every token of a file with a comment in
  square brackets, directives, labelled loops, a function literal
  and type switches inside one another, ranges of two lines from a
  directive, a file named the long way round, a library of two files
  and a package with two assembly files, and an import whose path
  is no string. `hovered.tsv` is for `textDocument/hover`, in the
  same folder with a text for `e.go` that has a `return` in
  functions of every shape: without a view, every return of a file
  on disk and of an open one, places inside and after the keyword
  and between the results, gopls's range beside the position, places
  where gopls shows nothing, places outside the file, files of other
  kinds and without a package, a file that does not parse, right
  after a change, and each format an editor names with each detail
  of `hoverKind`. It asks only where the hover is built.
  `hoveredexpr.tsv` is for the hover of an expression that is no
  name and no constant, with a text for `e.go` that has every kind
  of them: a place in each, found by the recorder as the first byte
  that no node inside the expression reaches, in a file that imports
  the library by two names, by a dot, by a name before a blank
  import (with the first sentence in place of the type) and by no
  name (as JSON), and eight of them in each format with each detail.
  `hoveredvar.tsv` is for the hover of a variable: package-level,
  local, exported or not, with doc comments of each kind
  `chooseDocComment` picks, a field reached through an exported
  receiver, the variable of a type-switch case, in each format with
  each detail and with `linksInHover` and `linkTarget` changed, in a
  file that imports the library with no name, and in a test variant.
  `hoveredfield.tsv` is for the hover of a field: at declarations with
  tags, docs and sizes of each kind (below ten, between size classes,
  past a type parameter, recursive), at uses through embedded fields
  of this package and the library, in a module whose path has no dot,
  and at a use placed at the offset of the declaration in another
  file.
  `hoveredfunc.tsv` is for the hover of a function, a method, a
  constant and a label: functions with and without doc comments,
  methods with named, blank and unnamed receivers, interface methods,
  methods promoted through embedded fields of this package and of the
  library, a generic function at its declaration, constants whose
  declaration differs from their value (iota, expressions, big
  numbers, long strings), in four formats and details, and uses of
  generic functions, inferred and explicit, around the 60 bytes where
  gopls breaks the line.
  `hoveredbuiltin.tsv` is for the hover of a built-in: with the file
  of the built-ins on disk, and opened by the editor with doc
  comments, comments of specs and fields, the made-up types gopls
  writes as common ones and no `append`, at uses of functions, types,
  constants, `nil`, the method of `error` and names of `unsafe`, and
  at names in that file itself, in five formats and details.
  `hoveredtype.tsv` is for the hover of a type: structs with
  comments, tags and unexported fields, one that wastes space,
  promoted fields (through a pointer, an unexported type, a cycle),
  methods of values and pointers, interfaces with methods of their
  own and embedded ones, aliases of defined types in this file,
  another file and another package and of a basic type, generic
  types, a type parameter, a defined pointer type, sizes with and
  without a class and a local type, at declarations and uses, in
  five formats and details.
  `hoveredpkg.tsv` is for the hover of a package: a package clause
  with a doc comment in a file whose build constraint asks for an
  older Go and in one that does not, a package without a doc
  comment, imports under the package's name, another name, `_` and
  `.`, of `unsafe` and of a package the go command does not list,
  and uses of those names, in five formats and details, the clause
  of the library, and the link of a name with `GOPRIVATE` and with a
  module of a version replaced by another.
  `hoveredcase.tsv` is for the hover of the clauses of type switches
  at the keyword, inside it and at the colon: over an interface of
  the package with types that implement it by value and by pointer,
  a generic one, an alias and one with a method of another interface,
  over interfaces of the library (sealed, with unexported and aliased
  types), an alias of an interface, interfaces nothing implements,
  `error` and `any`, with concrete, eclipsed, interface, `nil` and
  `default` clauses, in four formats and details.
  `hoveredconst.tsv` is for the hover of constant expressions at
  every byte of 21 lines: rune literals with escapes, bytes that are
  no UTF-8 and characters without a name or with a shared one,
  numbers to other bases (code points, surrogates, past Unicode, past
  64 bits), strings with escape sequences, raw strings with a
  backslash and a carriage return, and values of every kind, four
  lines to a session because gopls logs a refresh of its imports
  with a duration in a long one, in Markdown and as the one line.
  `typedefed.tsv` is for type definitions at every token of the
  files of `defs` and of a file with each kind of type, in sessions
  of at most 100 asks, with ranges, files of other kinds and
  stand-ins for `builtin.go` and `unsafe.go` that leave basic types
  out. gopls races its diagnostics against the message that the
  load finished in the first recording of a cold machine; the
  recording taken is the one that a second and third run agree on.
  `referenced.tsv` is for `textDocument/references`,
  in the folder `refs`: without a view, files on disk, names in
  their package, in the packages that import it and in those
  further off, with the declarations and without, a package by its
  name, the tests of a package listed (the package made for the
  test, the test outside it and the package between), gopls's range
  beside the position and requests without a context, places
  outside the file, files of other kinds and without a package, a
  file named the long way round, what the editor calls an open
  file, files that do not parse, an import path Go refuses, a type
  switch without a clause, and right after changes: to a
  file with uses, to the library, and after the files are closed again,
  when gopls asks for the stale packages before it answers about a
  name other packages can use or about a package, and does not for
  a field they cannot name or a test without a package under test;
  and a field of a type with a parameter, which gopls finds through
  instances in its package only.
  `swept.tsv` asks for the references at every token of the files
  that use the library (the root package, the package on top and
  the module beside the folder), and `sweptlib.tsv` at every token
  of the library, its tests and the package between, with the
  declarations, and of the library once more without, in sessions
  of at most 100 requests. `referencedm.tsv` asks for the
  references, with the declarations, at every token of the file of
  `implemented.tsv` with each kind of type and method, and at four
  methods with the test variant listed; `referencedma.tsv` and
  `referencedml.tsv` at every token of the two packages of
  `implacross.tsv`, one file each. `tokened.tsv` asks for the
  semantic tokens of four files, whole, at each line and across
  lines, and `tokenedt.tsv` of six more (names that resolve to nothing, an
  alias of an instance, a repaired method name), then with settings that
  turn kinds and modifiers off, editors that take fewer kinds, and
  files on disk and of other kinds. `sought.tsv` and `soughtc.tsv`
  ask twelve queries with each symbol matcher, style and scope,
  `soughtq.tsv` every query of the recorder with the default
  settings in the workspace and in all packages, `soughtf.tsv` with
  the fuzzy matcher and with the test of a package listed, and
  `soughtx.tsv` with other files open, directory filters, after
  changes, before a view and with two folders; the recorder sorts
  each run of symbols of one name by place, as rgopls does.
  `hinted.tsv` to `hintedc.tsv` ask for the inlay hints of one file
  with two kinds each on alone, whole, at every other line and in odd
  ranges, with the packages of `defs/std` that stand in for Go's
  library listed, and `hintedx.tsv` in other files and kinds of file,
  with every kind off or misspelt and after changes. All
  thirty-six
  are written by
  `../../../tools/gofixtures/record.sh seeds`, never by hand. They are
  separate files because a test may include at most a megabyte, so a
  new subject gets a group in the recorder's `seedGroups` and a file
  here.
- `progress.rs` tests what no recording holds of work-done progress:
  that every work has a token of its own, that requests are answered
  while the telemetry prompt waits for its token, the tokens gopls dies
  of, and broken input while a token is waited for.

A record holds the steps of an editor, each with the number of messages
gopls sent after it, and then how the session ends: `close` when the
editor closes the input, `wait` when gopls ends by itself. The test
waits for that many messages before it takes the next step, because the
recorder did. What came after one step is compared in a fixed order:
the answer to the step if it is a `$/cancelRequest`, then the other
answers, then everything else that neither tells what is wrong with a
file, ends work nor logs, then the diagnostics and then the ends of
work, each sorted by their text, then the log messages. gopls sends
diagnostics, ends and logs from other goroutines, and writes an answer
beside what the next goroutine sends, so their places differ from run
to run. For the same reason the lines of the message that lists the
folders without a view are sorted, by the recorder and by the test:
gopls lists them in the order of a Go map. So are the watchers of a
registration. gopls loads and diagnoses each view from a goroutine of its own and
runs the commands of a load side by side, so the log messages of a
step are sorted too when it has two loads, two new views, messages
about two views or, with the setting `verboseOutput`, the log of a
command, and the time a command took is written `0s`. The lines of the `go` log are sorted when a
load is among them. The recorder also writes
one wording for the two that gopls has for a folder it loads after its
request was cancelled (`settled` in `dump/sessions.go`).

A token of work-done progress is drawn by the server, so the recorder
and the test write its place in the session instead: `$1` for the first
token, `$2` for the second, also where an error names the token in
its text. A step that names a token by its place is sent with the
token itself (`unnamed`), so a session can name work that goes on.

A session that names `$DIR` gets a directory of its own under that
name: the recorder runs gopls in a new directory `ws` with a file
`b.txt`, a directory `sub` and modules and workspaces of several
kinds (`places.rs`), and writes `$DIR` for its path. The test
makes the same directory, with the same name, because gopls names a
folder after the last part of its path. Most sessions find no `go`
command: the recorder gives gopls an empty directory as `PATH`, and
the server here gets none.

A session whose first line is `go 0 <script>` has a `go` command: a
shell script that stands in for it, which the recorder writes to the
directory `bin` beside `ws` and the test does too
(`places::stand_in`). That directory is the whole `PATH`, so the
script uses nothing but what the shell has built in. The test's
copy differs in one thing: it writes a line of the log to a file of
its process and appends that with `/bin/cat`, in one write. The
shell writes a line longer than its buffer in parts, and the
commands of one load run side by side, so two lines with an unsaved
text of 20 kB came out mixed now and then, which failed the seed
with the deep selection in a run of the gate from time to time. Two
shells that append such lines at once mixed 14 of 600 lines as the
recorder's script writes them and none of 3,000 this way. It answers
`go env`, the release tags, `go version`, the sizes of types and the
list of packages as the session wants them, fails for everything
else, and writes each start down in a file
`golog`: the working directory, the arguments, with the unsaved texts
in place of the flag that hands them over, and five variables. The
last line of the answer, `go <text>`, is that file, so the test also
proves that the server starts the same commands in the same places
with the same variables as gopls. The recorder runs gopls in `ws`, and
the test tells the server that `ws` is its working directory
(`Surroundings::within`): a folder without a path is asked about
there. gopls asks `go env` for its names in
the order of a Go map, and the recorder sorts them. The directory
above `ws` is written `$HOME`: Go names the path of the command when
it cannot start it. The recorder starts gopls without the variables
whose names begin with `GO`, which `record.sh` sets for its own use of
the go command. A stand-in of the sessions with listed packages
answers a query by its text (`For`), also only once (`Once`), so
that a package can come back changed when it is asked for again.
Half of the random sessions with a `go`
command have one that fails to tell the Go environment, and start
most often with an `initialize` that names folders and with
`initialized`, so that what follows finds a server that asks the
command about every folder it hears of. The other half
(`loadSession` of the recorder) have one that tells it, folders of
every kind with the `initialize` and later, settings and editors that
change what is watched, an answer to every call gopls may make, and
no step that gopls would look at files for. Half of those watch no
directory by itself, and the others have folders whose views lie
apart, because what gopls registers for the last view of a step
otherwise differs from run to run ("Differences from gopls" in
`../CLAUDE.md`). One random session in eight (`fileSession`) opens,
changes, saves and closes files in folders with views, with a `go`
command that never tells the sizes of types, so that every load
fails. Its files are such that gopls keeps the views of the folders.
With two views it names Go files of the views alone, opens each
once and waits before the whole diagnosis, because which view says
first that it does not load differs from run to run otherwise. An
editor that shows progress answers each question for a token right
after the step that brought it: the recorder does not take down what
is sent while gopls waits for an answer.

The sessions of `record.sh typed` (`typedSession`) open, change and
close the files of packages that the `go` command lists, with texts
that have errors of types and a few random edits. They are compared
with `RGOPLS_SESSIONS` like the others, and three kinds of them are
expected to differ ("Differences from gopls" in `../CLAUDE.md`):
those in which a gopls analyzer speaks or takes a tag away, those
with the message for a package that is not checked (a syntax error
below a `//line` comment that names a file), and those with two
diagnostics at one range with the same words, which gopls orders by
chance. Record them on a machine that does nothing else: the
recorder takes a step for done after 200 ms of silence past the
delay, and on a busy machine that cuts gopls short in one session of
200.

The sessions of `record.sh highlit` (`highlitSession`) do the same
in the texts of the highlight seeds too, and ask for highlights
between; three in five put the whole diagnosis off for an hour. They
differ where the typed ones do, and a highlight in a package that is
not checked is refused.

gopls does part of its work on a folder after its last message about
it, such as asking the `go` command about a folder it then has a view
of already. The recorder waits for that before the next step. The
test waits before it ends a session that the server did not end: it
sends a request no server knows and takes the answer, which the
server gives in turn (`Session::settle`). It does not when the server
waits for an answer of the editor, or after a step of raw bytes.

The server here runs with a clock that stands still at the time the
recorder writes in place of gopls's, and calls itself `$GOPLS`, which
the recorder writes in place of the path of the gopls binary.
