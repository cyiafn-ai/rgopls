# crates/marker/src

- `lib.rs` declares the modules and exports their items.
- `archive.rs` is `Test`: an archive with each file's `Kind`, the skip
  reason, flags, settings, environment and notes. `Test::load` is
  upstream's `loadMarkerTest`.
- `flags.rs` is `Flags`: the words of the `flags` file read as Go's `flag`
  package reads a command line.
- `fault.rs` is `LoadError`.
- `skip.rs` says whether a test runs on this machine, in upstream's words.
- `play.rs` is `run`, the body of upstream's `Test` for one test: sandbox,
  editor, the MCP client when the test asks for it, open every file,
  collect the diagnostics, value markers, action markers, and the checks
  at the end. `Server` is what a caller connects the test to.
- `run.rs` is `Run`, the state of a test while it runs, and `Mark`, a note
  with its file.
- `outcome.rs` is `Outcome`, how a test ends, and `Halt`, why a marker
  stops.
- `markers.rs` is the table from the name of a note to its marker.
- `args.rs` turns the arguments of a note into what a marker takes:
  places, matchers, expressions and names. Upstream's `convertArgs`.
- `named.rs` does the same for the named arguments: upstream's `namedArg`
  and `namedArgFunc`. It also reports the named arguments a marker does
  not take.
- `locate.rs` finds the place a marker names on its line, and shows a
  place in a report as upstream's `fmtLoc` does and in expected output
  as its `fmtLocForGolden` does.
- `golden.rs` is the expected output: comparing with it, and the check
  that the archive is what the run would write.
- `wire.rs` turns positions and places into JSON and back, and says
  whether Go reads a JSON value into a struct.
- `navigate.rs` has the markers `loc`, `defloc`, `def`, `typedef`, `refs`
  and `implementation`.
- `inspect.rs` has `diag`, `hover`, `hovererr` and `signature`.
- `rewrite.rs` has `rename`, `renameerr`, `preparerename` and `format`,
  and upstream's `checkDiffs`: the diffs of the expected output have to make of each
  file what the server's changes make of it. `check_changed_files` is
  upstream's `checkChangedFiles`, for expected output that holds whole
  files.
- `codeaction.rs` has `codeaction`, `quickfix` and `quickfixerr`.
- `action.rs` is what those three do with a server: upstream's
  `resolveCodeAction`, which finds the one action of a kind and asks for
  its edit, and `applyCodeAction`, which takes the changes of the edit or
  runs the command, with answers to the questions the command asks.
- `completion.rs` has `item`, `complete`, `rank`, `snippet` and
  `acceptcompletion`, and upstream's `filterBuiltinsAndKeywords`.
- `highlight.rs` has `hiloc`, `highlight` and `highlightall`.
- `tokens.rs` has `token`, and what upstream's editor makes of the
  numbers a server sends for semantic tokens: `interpretTokens`.
- `ranges.rs` has `foldingrange`, `selectionrange`, `inlayhints` and
  `documentlink`: the markers that write what the server says of a whole
  file into text.
- `hierarchy.rs` has `incomingcalls`, `outgoingcalls`, `subtypes` and
  `supertypes`.
- `symbols.rs` has `symbol` and `workspacesymbol`.
- `lenses.rs` has `codelenses`, which reads the `codelens` notes of its
  file: upstream's `consumeExtraNotes`.
- `targets.rs` has `target` and `resolvetarget`.
- `tools.rs` has `mcptool`, which calls a tool of the server's MCP side.
- `changes.rs` is upstream's `changedFiles`: what a list of document
  changes (edits, and files created, renamed and deleted) leaves in each
  file, without changing anything.
- `patch.rs` applies a unified diff as upstream's `diff.ApplyUnified`
  does, and writes one for the reports.
- `suite.rs` lists the tests of a directory, runs them all against a
  server, and holds the result to a list of the tests that pass. It
  starts the server of a test with `-mcp` so that it serves MCP, and
  finds where.
- `tests.rs` compares the loader with the answers of upstream's loader.
- `replay.rs`, for tests, is a server that plays back the messages of a
  recorded run and checks what the editor and the MCP client send. It
  also has the two checks that need a recording of every test or a real
  server.
- `cases.rs` tests the runner on `testdata/cases`.
- `crafted.rs` tests it on answers that gopls does not give, each put in
  the place of a recorded one.
- `crafted_completion.rs` does the same for the completion markers,
  `crafted_ranges.rs` for the markers of `highlight.rs`, `tokens.rs`,
  for `signature`, `foldingrange` and `selectionrange`,
  `crafted_walk.rs` for the markers of `hierarchy.rs` and `targets.rs`
  and for `preparerename`, and `crafted_outline.rs` for the markers of
  `symbols.rs` and `lenses.rs` and for `inlayhints` and `documentlink`.
  `crafted_tools.rs` does it for `mcptool` and for how the MCP client
  says hello, and has a server that asks the editor something while a
  tool runs.
- `testdata/` holds upstream's answers: `vendored.tsv` for the 408
  vendored tests and `cases.tsv` for 75 small archives, 31 of which
  upstream refuses, both for the loader.
- `testdata/cases/` holds eleven small tests written for the runner, with
  every marker it has: `navigate.txt`, `inspect.txt`, `pull.txt` for a
  server that is asked for its diagnostics, `rewrite.txt` for the
  markers that check edits, `fix.txt` for the markers that apply a code
  action, `command.txt` for the same markers when the editor does
  not ask for the edit of an action and has to run its command,
  `complete.txt` for the completion markers, `ranges.txt` for
  highlights, semantic tokens, signatures, folding ranges and selection
  ranges, `walk.txt` for call and type hierarchies, `preparerename` and
  the target markers, `outline.txt` for symbols, inlay hints,
  document links and code lenses, and `tools.txt` for the MCP tools.
  Beside each are the messages of a run under upstream's runner.
  `variants.jsonl` lists 678 changes to the eleven, one
  JSON object a line: the archive, a name, and pairs of old and new text.
  `verdicts.jsonl` says how upstream's runner ends on each and what it
  reports.

## What the code alone does not show

- A test file is classified once, by name, into `Test::kinds`. Everything
  else is a view of the archive through that list, so no file is copied.
- `Flags` keeps the flags as written and answers by scanning them. A test
  has a handful, and three kinds of flag with thirteen names would
  otherwise be thirteen fields.
- A flag that takes a value takes the next word whatever it is: `-min_go
  -cgo` sets `min_go` to `-cgo`, as in Go.
- The settings keep a key that is written twice. `json::Object::get` gives
  the later value, which is what Go's map holds.
- An empty `skip` file does not skip the test, as upstream.
- A marker returns `Halt::Error` to report one thing and end, and calls
  `Run::error` to report and go on. Upstream's markers do the second and
  return. `Halt::Fatal` ends the whole test: the server is gone, or it
  answered a request that upstream's editor treats as fatal.
- The order of the requests is upstream's, and the recordings hold the
  runner to it: value markers in the order of the notes, then action
  markers in that order. The arguments of a marker are converted before
  it asks anything, and a named argument is read where upstream reads it.
- What the requests carry is upstream's too, down to members a server
  ignores: `textDocument/definition` says nothing is selected, the other
  requests about a place say the place is.
- The server is asked for diagnostics only when it says it answers that,
  and only for Go files. Otherwise the runner takes what was published
  once the server has finished with every opened file.
- A variant must leave the requests of its archive as they are, because
  it is replayed against the recording of the archive: only the text of
  the opened files may differ. A marker that is broken on purpose goes in
  the place of the spare `loc` marker, which asks nothing.
- Each report is compared with upstream's word for word, in sorted order,
  because upstream reports some things in the order of a Go map. Where
  upstream goes on with a diff of two texts or two lists, only the first
  line is compared.
- The runner does not have upstream's line diff. Where upstream shows the
  diff between a file before and after a change, `patch::unified` writes
  one change from the first line that differs to the last. That is
  upstream's text when one run of lines changed, which holds for every
  variant in `testdata/cases`, and another way to write the same change
  when more did. Expected output is never compared with it: upstream
  applies the expected diff and compares the result, and lets two diffs
  of one file differ in the check of the archive at the end.
- A note on a line that a rename changes is part of the diffs. The notes
  of `rewrite.txt` that the variants change are on lines of their own.
  `fix.txt` and `command.txt` do the same, and their expected output
  that holds a whole file is of `b.go`, which no variant changes.
  `@acceptcompletion` finds its place on the line of its note, so in
  `complete.txt` each such note has a file of its own, and a variant
  that changes the note changes the expected output with it.
- A code action, a diagnostic and a command go back to the server as
  the JSON it sent. Upstream reads each into a Go struct and writes it
  again, which drops members the struct does not know and lists that
  are empty. gopls sends neither.
- `capabilities.json` with `"resolveSupport": {}` leaves the editor
  asking for edits, because Go fills the struct it already has. Only
  `null` or an empty `properties` list stops it, as in `command.txt`.
  gopls then still answers `codeAction/resolve` without an edit when the
  editor says it keeps no `data`, and the command runs.
- The editor collects what `workspace/applyEdit` asks for and makes no
  change. Upstream's makes the changes that arrive outside a code action.
  `action::apply` drops those, and gopls sends none.
- The questions of a command are answered for five rounds, each a
  `command/resolve` inside the command `gopls.lsp`, as an editor asks
  that cannot send a method of its own. `command.txt` plays gopls's
  dragon game to get three, four and six rounds.
- What a server would have to send to reach some reports gopls never
  sends: a file created twice, an edit to a deleted file, a directory
  renamed or deleted with what is in it, two code actions of one kind,
  an action with neither edit nor command or with both. `crafted.rs` puts
  such answers in the place of a recorded one. Those reports are
  upstream's by reading its code, not by running it.
- An answer that upstream's editor cannot read into its Go structs, such
  as a document change of an unknown kind, fails there where the answer
  arrives. Here it fails where the runner uses it, so the same text can
  follow another prefix, `changedFiles failed` for `resolveCodeAction
  failed`.
- `complete` and `snippet` leave out the names of Go's universe, which
  upstream asks `go/types` for. `completion.rs` lists the 44 names of
  go1.27. The list moves to the type checker once rgopls has one.
- Go reads the edit of a completion item as one with a range to insert
  at and a range to replace, whatever the server sent, and
  `acceptcompletion` inserts. An edit with one `range` is therefore
  made at the start of the file. gopls sends both ranges.
- `acceptcompletion` makes the edit in the file of its note, also when
  the place it completes at is in another file. `d.go` of
  `complete.txt` holds the runner to that.
- Of an answer to `textDocument/completion` only the outermost value is
  checked as Go's `json` would: a list in the place of the object ends
  the test. An item with a member of the wrong type is read as an item
  without it, where upstream's editor fails.
- A value marker binds a name to a place, a completion item, a
  highlight or a target: `run::Bound`. A marker that takes one kind reports a name
  of another kind with its Go type and value, as upstream's `convert`.
- `highlight` and `highlightall` ask about the file of their note, with
  the range of the highlight, wherever `hiloc` found it. The request
  says that nothing is selected.
- `highlightall` shows the place it asked about as where it is in the
  archive, and `highlight` shows the highlight as Go writes the struct:
  upstream's report function rewrites a place and nothing else.
- The names of the token types and modifiers are the ones the server
  gave when it was initialized. The text of a token is not read: no
  marker checks it.
- `foldingrange` compares byte for byte and reports expected output
  that the archive lacks as a mismatch. `selectionrange` and the other
  markers that compare text add a last newline and report it as
  missing.
- `selectionrange` shows 15 bytes from each end of a long text, which
  can cut a character. Go quotes each byte of the piece as `\x`.
- Upstream panics on `nil` where a marker takes text, on `_` where it
  takes expected output, and in `ApplyUnified` on a line that starts
  with `@` and names no line of the file. It also panics when
  `@codeaction` gets `answers` that are no string, a check whose value
  does not convert on an action that works, or a command the server
  resolves to `null`, when the server completes with `null`, and when
  `acceptcompletion` picks an item without an edit. It panics when the
  server answers `null` for semantic tokens or sends numbers that are
  no groups of five, and when a folding range lacks a line or a
  character. It panics on an inlay hint without a label, on a document
  symbol that is no object, and when `preparerename` wants a rename
  without a `span` and the server prepares none. The runner reports an
  error.
- The check of the archive at the end does not add expected output that
  the archive lacks, as upstream does: a marker that names such output
  fails, and then nothing is compared.
- `show` reports an error itself when it is given no place at all, as
  `fmtLoc` does, and when the place is not in the file, which it then
  shows at line 0. That is why it takes the run to change.
- A note that is no marker waits in `Run::extra` for a marker that reads
  it. `codelenses` takes the `codelens` notes of its file and reports
  what is wrong with one at that note. What is left at the end is
  reported as unused, a line for each name in each file.
- A hierarchy item goes back to the server as the JSON it sent, like a
  code action. The types around a type are compared in the order the
  server gives them, the calls of a function in any order.
- `preparerename` ignores where the rename is unless the note gives
  `span`. A `span` that is no place is reported twice, as upstream
  does: its report function shows the place it fell back to, which is
  none, and complains about that too.
- `resolvetarget` tells a list of targets that is not there from an
  empty one, as Go does: a note that wants no target passes on `null`
  and fails on `[]`.
- The MCP client connects once the server has loaded the workspace and
  shown no message, and before any file is opened, as upstream's does.
  A replay holds the runner to that order only loosely: a message that
  is posted early waits for its line. `crafted_tools.rs` has the test
  for a client that says hello too early.
- While `mcptool` waits for a tool, the editor takes in what the server
  sends and answers what it asks: upstream's editor does that on a
  thread of its own, and a tool that waits for such an answer would
  otherwise never end. While the client says hello the editor does not,
  and gopls asks nothing then.
- The arguments of `mcptool` go to the tool as Go has them after reading
  the JSON into a map: numbers are floats and a key that is written
  twice is there once. Upstream writes the map with its keys in order
  and `<` as an escape, which is the same JSON to a server. A number
  too large for a float is an error in Go and infinity here.
- `mcptool` compares with nothing when the archive lacks the expected
  output or the note names none, and a tool always answers at least a
  line end, so such a note fails with a diff and not with a missing
  file. Text that a tool marks as an error is text like any other.
- A session with the MCP tools has no goodbye: the SDK's client posts
  nothing when it closes, and the session here ends with the server.
- `symbol` compares byte for byte, like `foldingrange`. A place in the
  expected output of `workspacesymbol` and `documentlink` has no line
  of the archive in it, and a file outside the test is `<external>`.
