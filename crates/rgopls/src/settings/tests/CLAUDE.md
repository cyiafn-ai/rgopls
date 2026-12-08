# crates/rgopls/src/settings/tests

- `mod.rs` declares the test modules.
- `agree.rs` compares with gopls: what `Settings::set` shows and keeps
  for the records of `seeds.tsv`, the defaults with `defaults.tsv`,
  and, when `RGOPLS_SETTINGS` names a file that
  `tools/gofixtures/record.sh settings` wrote, 100,000 inputs more.
- `order.rs` tests the cases where gopls does one thing or another by
  the order of a Go map, and `Settings::set` always the same.
- `seeds.tsv` is gopls's answer for every setting alone with values of
  every kind, and for the sequences the recorder lists. Of the values
  that give one setting the same answer, only the first is in it. It
  is written by `record.sh seeds`, never by hand.
- `defaults.tsv` is every field of gopls's options that a setting
  writes, with its value before anything is set, as JSON. Written by
  `record.sh seeds` too.

A record is two Go string literals with a tab between. The first is a
JSON array of values, each handed to `Set` on the options the one
before left. The second has a line for each value, a dash or `1` and
the message quoted, and then a line `Field=json` for each field that
is no longer at its default, by the name of the Go field. Where gopls
gave more than one answer in 160 runs, all are there with a line `or`
between two, and any of them is right.
