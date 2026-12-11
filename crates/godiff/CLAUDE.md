# crates/godiff

gopls's diff of two texts: `diff.Strings` and `diff.Bytes` of
`golang.org/x/tools/internal/diff`, with the edits Go gives, byte for
byte. Formatting answers these edits, so an editor sees the same
changes from rgopls as from gopls only if the diff stops and joins
where Go's does.

- `Cargo.toml` inherits everything from the workspace. `hexcode` and
  `recorded` are for the tests only.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records Go's edits for pairs
  of texts: `main.go` is all of it. It is its own Go module, named
  under `golang.org/x/tools` so that it may import Go's internal
  package, and nothing in the gate builds it.

## Checking against Go

```sh
cd crates/godiff/tools/gofixtures
GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . -seeds > ../../src/diffs.tsv
GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . -n 100000 > /tmp/godiff.tsv
GODIFF_FIXTURES=/tmp/godiff.tsv cargo test --release -p godiff
```

The texts are the Go files of the marker tests, cut, mutated, and
paired with their gofmt form, and short texts of a few letters, which
make the search stop after its 50 steps from each end. On 2026-12-11
the edits agreed with Go on 100,000 random pairs. Of 30 deliberate
mistakes the seeds catch 24. The other 6 changed no answer in those
pairs nor in 200,000 pairs that a broken and a good build diffed:
ties in `sort` that cannot happen once `fix` has cut the runs apart,
an `append` whose run cannot skip in one text only, `fix` going on
after a run is used up, the parity test with a negative sum, and
`two_lcs` taking the `v == 0` case by its later branch.
