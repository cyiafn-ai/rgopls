# crates/rgopls/src/serve/tests

- `mod.rs` declares the test modules.
- `sessions.rs` plays whole sessions to `run` over channels and compares
  what comes back with gopls: with `sessions.tsv`, `settings.tsv`,
  `progress.tsv`, `documents.tsv`, `folders.tsv` and `goenv.tsv` in
  the gate, and
  with a file of 12,000 more when `RGOPLS_SESSIONS` names one. A
  session that gets too few messages after a step is given up, and the
  seed sessions run eight at a time, so a server that says nothing
  fails the test in seconds. `Session` is the server and the editor's
  ends of it, which the other tests here use too.
- `unrecorded.rs` tests what the recorder cannot record of a session:
  requests that pile up behind one that waits for the editor, one of
  them cancelled before its turn, the parameters gopls dies of, a
  closed output, what follows `exit`, that the threads end with the
  input, that broken input decides the exit code also while a
  request waits for the editor, and that the files of a session take
  an edit past the end of a text, which no range gives.
- `views.rs` tests what no recording holds of folders: how the `go`
  command is looked for in `PATH`, with directories it makes for the
  purpose, what the server says once the command has told the Go
  environment of a folder, and the order in which folders without a
  view are listed. It is for Unix, where a file has mode bits.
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
  environment of a folder. All six are written by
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
gopls lists them in the order of a Go map. The recorder also writes
one wording for the two that gopls has for a folder it loads after its
request was cancelled (`settled` in `dump/sessions.go`).

A token of work-done progress is drawn by the server, so the recorder
and the test write its place in the session instead: `$1` for the first
token, `$2` for the second.

A session that names `$DIR` gets a directory of its own under that
name: the recorder runs gopls in a new directory `ws` with a file
`b.txt` and a directory `sub`, and writes `$DIR` for its path. The test
makes the same directory, with the same name, because gopls names a
folder after the last part of its path. Most sessions find no `go`
command: the recorder gives gopls an empty directory as `PATH`, and
the server here gets none.

A session whose first line is `go 0 <script>` has a `go` command: a
shell script that stands in for it, which the recorder writes to the
directory `bin` beside `ws` and the test does too
(`recorded::program`). That directory is the whole `PATH`, so the
script uses nothing but what the shell has built in. It answers
`go env`, the release tags and `go version` as the session wants them,
fails for everything else, and writes each start down in a file
`golog`: the working directory, the arguments and four variables. The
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
the go command. No stand-in answers all three but in a session that
was shut down before, because gopls then goes on to load packages,
which the server here does not. A random session with a `go` command
starts most often with an `initialize` that names folders and with
`initialized`, so that what follows finds a server that asks the
command about every folder it hears of.

The server here runs with a clock that stands still at the time the
recorder writes in place of gopls's, and calls itself `$GOPLS`, which
the recorder writes in place of the path of the gopls binary.
