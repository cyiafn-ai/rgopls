# crates/gosort

Go's `slices.SortFunc`. The sort is not stable, and where it leaves
equal elements shows in what gofmt prints and in what gopls answers, so
both have to sort as Go does. `sort.Slice` and `sort.Sort` run the same
algorithm.

- `Cargo.toml` inherits everything from the workspace. `recorded` is
  for the tests only.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records where Go's sort
  leaves equal elements: `main.go` is all of it. It is its own Go
  module, and nothing in the gate builds it.

## Checking against Go

```sh
cd crates/gosort/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/sorted.tsv
GOTOOLCHAIN=go1.27.0 go run . > /tmp/gosort.tsv
GOSORT_FIXTURES=/tmp/gosort.tsv cargo test --release -p gosort fixtures
```

A list is numbers that the sort compares without their last digit. The
digit tells equal elements apart, so the answer shows where each ended
up. The seeds are every length up to 13, where Go changes from an
insertion sort, the shapes of the tests of Go's `sort` package, lists
that McIlroy's adversary builds while the sort compares them, on which
it falls back to its heap sort, and six lists that showed a deliberate
mistake the others let pass. On 2026-12-09 the sort agreed with Go 1.27
on 200,000 random lists.
