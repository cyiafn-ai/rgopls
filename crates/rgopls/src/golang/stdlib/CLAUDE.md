# crates/rgopls/src/golang/stdlib

The Go release that brought each symbol of the standard library: the
manifest of x/tools' `internal/stdlib`, which gopls's completion asks
so as not to offer what a module's Go version lacks.

- `mod.rs` reads the table once and is `packages` (every package
  path, sorted), `has_package`, `symbols_of` (the symbols of one
  package, with the signature of each function), `at_least`
  (`versions.AtLeast`), and `too_new`, x/tools'
  `TooNewStdSymbols` for one package: the objects of the package, and
  the fields and methods of its types, that came after the version.
  An empty version counts as new enough for everything, as Go's
  `versions.Before` does.
- `symbols.tsv` is the table: one line per symbol, the import path,
  the name (`Type.Method` for methods and fields), a kind letter (`C`
  const, `F` field, `f` func, `M` method, `T` type, `V` var) and the
  minor version of Go 1, 0 for Go 1.0, then for a function its type
  as `func(s string) int`; a package without symbols has
  a line with its path alone. `record.sh stdlib` writes it from the
  manifest of the x/tools that gopls v0.24.0 requires.
