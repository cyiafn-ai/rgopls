# Upstream x/mod test data

Files copied without change from `golang.org/x/mod`, the Go module that
reads `go.mod` and `go.work` files. `crates/gomodfile` is tested against
them.

- Source: module `golang.org/x/mod` at `v0.41.0`
  (commit `d0a27b2d4a48460806692bf5c87fc157c3c65292` of
  `https://go.googlesource.com/mod`), the release gopls v0.24.0 is built
  with.
- `LICENSE` is the upstream licence (BSD 3-clause, The Go Authors). It covers
  everything in this directory.
- `modfile/testdata/` is upstream's `modfile/testdata/`: 33 files. A `.in`
  file is an input and the `.golden` file of the same name is how Go prints
  it. `work/` holds the same for `go.work` files.

## Rules

- Never edit a file here. A test that `gomodfile` fails is fixed in
  `gomodfile`.
- `.gitattributes` at the root turns off line-ending conversion for this
  tree.
- To move to a newer x/mod, replace the whole tree from the module zip at
  `https://proxy.golang.org/golang.org/x/mod/@v/<version>.zip`, then update
  the version, commit and file count above and in the tests that assert
  them.
