# crates/gofmt/src

- `lib.rs` is the public face: `Mode` and `Config`, which are Go's
  `printer.Mode` and `printer.Config`, and the exports.
- `format.rs` is `source`, Go's `format.Source`: a whole file with its
  imports sorted, or a list of declarations or of statements, which is
  parsed inside a made-up file and cut out of what the printer gives.
- `imports.rs` is `Sorted`, what Go's `ast.SortImports` changes in a
  file.
- `sort.rs` is `sort_by`, Go's `slices.SortFunc`.
- `printer/` is Go's `go/printer`.
- `tests/` compares the crate with Go's answers.

## Sorting imports without changing the tree

Go's `SortImports` rewrites the tree and the line table: the specs of a
run of consecutive lines trade places, each takes the position of the
spec that was in its place, comments on those lines move with their
specs, and the line of a removed duplicate is merged into the next. A
`gosyntax` tree does not change. `Sorted` holds what the printer reads
instead: for each import block the specs in their new order with their
new positions, the new slash of each comment that moved, the comment
groups of the file in their new order, and the line table after the
merges. The printer asks it in four places: `gen_decl` and
`import_spec` in `printer/decls.rs`, `Printer::slash` for every
comment, and `print` for the groups and the lines.

`Sorted::of` goes through the runs in Go's order, because each step
reads what the steps before it changed: a merged line moves every line
after it, and the comments of a later run are found by their new places.

## Why the sort is Go's

`slices.SortFunc` is a pattern-defeating quicksort, which is not stable.
Two import specs can compare equal and still print differently: the
same path and name with the comments `// c` and `/* c */` have the same
comment text. So the order of equal elements is part of gofmt's output,
and `sort.rs` is Go's algorithm step for step, with its pivot choice,
its xorshift generator seeded by the length, and its fall back to heap
sort. The `sort` records of the seeds compare it with Go directly on
lists whose equal elements can be told apart.

`sort_groups` leaves a range alone that is already in order. Go sorts it
anyway and gets the same: an insertion sort up to twelve elements, and
above that a range in order has no swaps in the pivot choice and passes
the partial insertion sort untouched.
