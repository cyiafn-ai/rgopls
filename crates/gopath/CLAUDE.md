# crates/gopath

File paths as Go handles them: a port of the parts of Go's `path` and
`path/filepath` that rgopls needs. Go prints cleaned paths in errors and
in the output of `go list`, so the cleaning has to be Go's and not that
of `std::path`, which keeps `..` and has no `Clean`.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies.
- `src/` holds the code.

## Differences from Go

- Paths are text with `/` between elements, as on every system but
  Windows. `filepath` on Windows also knows `\` and volume names. Nothing
  here does, and rgopls on Windows will have to add it.
- Only what a caller needed is ported: `clean`, `join`, `dir`, `ext`,
  `is_abs` and `rel`. `Base` is `join` for many names in one directory, which the
  load of packages has for every file of a package: it cleans the
  directory once.
