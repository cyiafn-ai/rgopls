# crates/rgopls/src/serve/tests

- `mod.rs` declares the test modules.
- `sessions.rs` plays whole sessions to `run` over channels and compares
  what comes back with gopls: with `sessions.tsv` in the gate, and with
  a file of 12,000 more when `RGOPLS_SESSIONS` names one. It also tests
  what the recorder cannot record: requests that pile up behind one that
  waits for the editor, a closed output, and what follows `exit`.
- `sessions.tsv` is what gopls does in the seed sessions of the
  recorder. It is written by `../../../tools/gofixtures/record.sh seeds`,
  never by hand.

A record holds the steps of an editor, each with the number of messages
gopls sent after it, and then how the session ends: `close` when the
editor closes the input, `wait` when gopls ends by itself. The test
waits for that many messages before it takes the next step, because the
recorder did. What came after one step is compared in a fixed order:
the answer to the step if it is a `$/cancelRequest`, then everything
that is no log message, then the log messages. gopls sends those from
other goroutines, so their place among the rest differs from run to run.

The server here runs with a clock that stands still at the time the
recorder writes in place of gopls's, and calls itself `$GOPLS`, which
the recorder writes in place of the path of the gopls binary.
