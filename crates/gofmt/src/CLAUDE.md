# crates/gofmt/src

- `lib.rs` is the public face: `Mode` and `Config`, which are Go's
  `printer.Mode` and `printer.Config`, and the exports: `source`,
  `print_file`, and `print_expr` and `print_bare`, Go's `Fprint` for one
  expression with the file set of its file and with an empty one,
  which gopls uses where it shows a type alone, `print_commented`, an
  expression with some comment groups of its file, which fill struct
  prints elements with, and `print_decl`, a
  declaration without its doc comment, which gopls shows for a
  built-in, and `print_type_spec`, a type spec without its comments,
  which it shows for a type.
- `format.rs` is `source`, Go's `format.Source`: a whole file with its
  imports sorted, or a list of declarations or of statements, which is
  parsed inside a made-up file and cut out of what the printer gives.
  Its syntax error is Go's text for the error list: the first error at
  its place after `//line` directives, then how many more there are.
  gopls answers that text to a formatting request on a broken file.
- `imports.rs` is `Sorted`, what Go's `ast.SortImports` changes in a
  file.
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
and `imports.rs` sorts with the crate `gosort`, which is Go's algorithm
step for step.

`sort_groups` leaves a range alone that is already in order. Go sorts it
anyway and gets the same: an insertion sort up to twelve elements, and
above that a range in order has no swaps in the pivot choice and passes
the partial insertion sort untouched.
