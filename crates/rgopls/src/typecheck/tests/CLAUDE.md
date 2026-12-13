# crates/rgopls/src/typecheck/tests

Tests of the checks of a view's packages on texts and lists of
packages made up here, for what no recorded session of the server
shows. Nothing here runs a server or a `go` command.

- `mod.rs` holds `World`, the texts with the number of their last
  change, and the helpers `package`, `pair` and `found`. Its tests
  are of what stands and what is checked again, the store that is
  given up, the package Go panics on, what is declined (an assembly
  file that cannot be read among it), and the Go version a package
  is checked at.
- `imports.rs` tests the words for an import without a package in
  each kind of view, the refusal of a package internal to another
  tree, and the import the `go` command said nothing of.
- `inspect.rs` tests the package a request asks for: what a
  diagnosis keeps of a check, the one more check of a package on
  disk, and the packages that give a request nothing.
- `places.rs` tests where an error that the checker gave one place
  ends (gopls's `typeErrorEndPos`), that a finding is placed in
  the UTF-16 units of its line, and the file of a position in the
  store's row (`Rows`).

A new case goes where its helper is. A test function stays under
60 lines: a list of cases with one loop, not one function per case.
