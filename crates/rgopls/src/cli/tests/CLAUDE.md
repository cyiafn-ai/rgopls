# crates/rgopls/src/cli/tests

- `mod.rs` declares the test modules.
- `lines.rs` compares `decide` with gopls on whole argument lists: with
  `lines.tsv` in the gate, and with a file of 30,000 more when
  `RGOPLS_LINES` names one. An answer is the command that would run, the
  flags set and the arguments left, or the exit code and the two outputs.
  The `version` command is run on both sides, because it only prints,
  so its answers are the output of gopls on the machine that recorded
  them: linux on amd64.
- `hints.rs` tests the hint for a misplaced flag on a deeper tree of
  commands than gopls has, where the nearest command above wins.
- `normalize.rs` is gopls's `TestNormalize`, its 44 cases as a table of
  text.
- `lines.tsv` is what gopls answers for the seeds of the recorder. It is
  written by `../../../tools/gofixtures/record.sh seeds`, never by hand.

gopls's other tests of the command line run the binary and are in the
`tests` directory of the crate.
