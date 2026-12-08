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
  editor, open every file, collect the diagnostics, value markers, action
  markers, and the checks at the end.
- `run.rs` is `Run`, the state of a test while it runs, and `Mark`, a note
  with its file.
- `outcome.rs` is `Outcome`, how a test ends, and `Halt`, why a marker
  stops.
- `markers.rs` is the table from the name of a note to its marker.
- `args.rs` turns the arguments of a note into what a marker takes:
  places, matchers, expressions and names. Upstream's `convertArgs`.
- `locate.rs` finds the place a marker names on its line, and shows a
  place in a report as upstream's `fmtLoc` does.
- `golden.rs` is the expected output: comparing with it, and the check
  that the archive is what the run would write.
- `wire.rs` turns positions and places into JSON and back.
- `navigate.rs` has the markers `loc`, `defloc`, `def`, `typedef`, `refs`
  and `implementation`.
- `inspect.rs` has `diag`, `hover` and `hovererr`.
- `suite.rs` lists the tests of a directory, runs them all against a
  server, and holds the result to a list of the tests that pass.
- `tests.rs` compares the loader with the answers of upstream's loader.
- `replay.rs`, for tests, is a server that plays back the messages of a
  recorded run and checks what the editor sends. It also has the two
  checks that need a recording of every test or a real server.
- `cases.rs` tests the runner on `testdata/cases`.
- `testdata/` holds upstream's answers: `vendored.tsv` for the 408
  vendored tests and `cases.tsv` for 75 small archives, 31 of which
  upstream refuses, both for the loader.
- `testdata/cases/` holds three small tests written for the runner, with
  every marker it has: `navigate.txt`, `inspect.txt`, and `pull.txt` for a
  server that is asked for its diagnostics. Beside each are the messages
  of a run under upstream's runner. `variants.jsonl` lists 107 changes to
  the three, one JSON object a line: the archive, a name, and pairs of old
  and new text. `verdicts.jsonl` says how upstream's runner ends on each
  and what it reports.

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
  upstream goes on with a diff, only the first line is compared.
- The check of the archive at the end leaves out two things upstream has,
  because no marker here can reach them yet: adding expected output that
  the archive lacks, and letting expected output that is a unified diff
  differ. They come with the markers that make edits.
- `show` reports an error itself when it is given no place at all, as
  `fmtLoc` does. That is why it takes the run to change.
