# crates/rgopls/src/serve/tests

- `mod.rs` declares the test modules.
- `sessions.rs` plays whole sessions to `run` over channels and compares
  what comes back with gopls: with `sessions.tsv`, `settings.tsv` and
  `progress.tsv` in the gate, and with a file of 12,000 more when
  `RGOPLS_SESSIONS` names one. It also tests
  what the recorder cannot record: requests that pile up behind one that
  waits for the editor, one of them cancelled before its turn, a closed
  output, what follows `exit`, that the threads end with the input, and
  that broken input decides the exit code also while a request waits
  for the editor. A session that gets too few messages after a step is
  given up, and the seed sessions run eight at a time, so a server that
  says nothing fails the test in seconds.
- `sessions.tsv` is what gopls does in the seed sessions of the
  recorder that are about the session itself: its lifecycle, parameters
  that do not fit, and editors that announce different things.
- `settings.tsv` is the same for the seed sessions about settings: those
  an editor sends with `initialize`, and those gopls asks for when they
  change.
- `progress.tsv` is the same for the seed sessions about work-done
  progress. All three are written by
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
answers, then everything else that neither ends work nor logs, then the
ends of work sorted by their text, then the log messages. gopls sends
ends and logs from other goroutines, and writes an answer beside what
the next goroutine sends, so their places differ from run to run.

A token of work-done progress is drawn by the server, so the recorder
and the test write its place in the session instead: `$1` for the first
token, `$2` for the second.

The server here runs with a clock that stands still at the time the
recorder writes in place of gopls's, and calls itself `$GOPLS`, which
the recorder writes in place of the path of the gopls binary.
