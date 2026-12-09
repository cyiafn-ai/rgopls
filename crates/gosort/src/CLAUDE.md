# crates/gosort/src

- `lib.rs` is the whole crate: `sort_by`, Go's `pdqsort_func` step for
  step, with its pivot choice, its xorshift generator seeded by the
  length, and its fall back to heap sort, and `sort_by_key`, which
  takes those steps only where two keys are equal. The tests compare
  both with Go's answers.
- `sorted.tsv` is Go's answer for each seed. The tool writes it. Never
  edit it by hand.

A caller that needs a stable order must not come here: equal elements
change places as they do in Go, and that is the point.

`sort_by_key` is for a long list that is nearly in order, such as the
folding ranges of a file: Go's sort takes about 700 instructions an
element on 24,000 of them, and the sort of the standard library finds
the runs. Without equal keys there is one right order, so its answer
is Go's. 138 of the 410 seeds have no equal keys and 272 have some.
`break_patterns` returns at once for fewer than 8 elements, as Go's
does. No list reaches that: 12 elements or fewer are sorted by
insertion.
