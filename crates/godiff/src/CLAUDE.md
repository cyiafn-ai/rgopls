# crates/godiff/src

- `lib.rs` is `diff` and `Edit`: equal texts have no edits, two ASCII
  texts are compared byte by byte, and any other pair rune by rune, as
  Go does. A byte that starts no encoding is U+FFFD there, three bytes
  wide, so later offsets are off by as much as Go's are. Callers that
  map offsets to lines must take them as Go's, not as places in the
  text.
- `lcs/` is Go's `internal/diff/lcs`.
- `tests.rs` compares the edits with Go's for the seeds and, when
  `GODIFF_FIXTURES` names one, for a larger recording.
- `diffs.tsv` is Go's answer for each seed. The tool writes it. Never
  edit it by hand.
