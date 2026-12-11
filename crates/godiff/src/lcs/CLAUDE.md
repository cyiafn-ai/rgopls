# crates/godiff/src/lcs

Go's `internal/diff/lcs` with `twosided`, step for step. The search
stops after `LIMIT` steps from each end, and which pieces it found by
then decides the edits, so nothing here may take a shorter path to an
equally long subsequence.

- `mod.rs` is `diff`, `Diff`, Go's triangular `label` as `Label`, and
  the search from both ends on `Graph`. Where Go would panic on a
  search that never meets, `twosided` answers no common items, which
  replaces everything.
- `runs.rs` is the runs the search finds (`Diag`) and Go's helpers on
  them: `prepend`, `append`, `overlap`, `fix`, `sort` with Go's unstable
  sort, and `to_diffs`.
