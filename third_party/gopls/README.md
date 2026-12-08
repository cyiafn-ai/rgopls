# Upstream gopls test data

Files copied without change from gopls, the Go language server. rgopls is
tested against them, so they define what "drop-in" means.

- Source: module `golang.org/x/tools/gopls` at `v0.24.0`
  (commit `1f9922d1dcc5836d5c5bcb552c8fed230f885372` of
  `https://go.googlesource.com/tools`, subdirectory `gopls`).
- Go toolchain the expected output was written for: `go1.27.0`.
- `LICENSE` is the upstream licence (BSD 3-clause, The Go Authors). It covers
  everything in this directory.
- `marker/testdata/` is upstream's `gopls/internal/test/marker/testdata/`: 408
  marker tests, one txtar archive each. Upstream's
  `gopls/internal/test/marker/doc.go` documents the format.
- `cmd/usage/` is upstream's `gopls/internal/cmd/usage/`: 31 files with the
  help of each command, which upstream's `help_test.go` compares with what
  `gopls <command> -h` prints.

## Rules

- Never edit a file here. A test that rgopls fails is fixed in rgopls.
- `.gitattributes` turns off line-ending conversion for this tree, because
  some tests depend on their CRLF bytes.
- To move to a newer gopls, replace the whole tree from the module zip at
  `https://proxy.golang.org/golang.org/x/tools/gopls/@v/<version>.zip`, then
  update the version, commit and file count above and in the tests that
  assert them.
