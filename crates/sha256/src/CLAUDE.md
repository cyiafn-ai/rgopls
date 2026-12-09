# crates/sha256/src

- `lib.rs` is the whole hash: `Sha256` with `update` and `finish`,
  `digest`, and the compression of one block.
- `tests.rs` compares with the examples of the standard and with Go's
  recorded digests, whole and in pieces that cross the end of a block
  in every way.
- `testdata/` holds `digests.tsv`, what `tools/gofixtures` recorded:
  an input and its digest on each line, in hexadecimal. Record it
  again, never edit it.

The length of the input is counted modulo 2^64 bytes, as Go counts it.
Nothing is indexed by a variable: the schedule is read through `get`
with positions the compiler can see are inside it, so no check is left
in the loop.
