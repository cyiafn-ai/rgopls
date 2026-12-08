# crates/rgopls

The language server: the `rgopls` binary that editors start in place of gopls.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes
  text as Go does in error messages, `jsonrpc` is the connection to the
  editor, `json` writes what goes over it, `lsptypes` decodes the
  parameters of a request as gopls does and `protocol` has gopls's
  URIs and positions. For tests only, `recorded`
  compares with what gopls answered, `goregexp` matches the patterns
  of gopls's own tests and `marker` runs gopls's marker tests. A dependency from outside the workspace needs
  the project owner's approval.
- `src/` holds the code: a library, and a binary that is a thin shell
  around it.
- `tests/` holds the tests that run the built binary.
- `passing.txt` lists the marker tests of gopls that rgopls passes. Add
  a name with the change that makes its test pass: the gate fails when
  a listed test fails.
- `tools/gofixtures/` asks gopls itself. `record.sh` installs gopls
  v0.24.0 and builds a recorder inside a copy of the gopls module,
  because the recorder calls gopls's internal `cmd` package:
  `tools/gofixtures/cmd/rgopls_decide.go` is added to that package and
  `tools/gofixtures/dump/` is the program. `record.sh table` writes the tables in `src/cli/table/`,
  `src/serve/table/` and `src/version/`, `record.sh seeds` the answers the gate compares
  with, `record.sh all > FILE` the answers for 30,000 more argument
  lists, for `RGOPLS_LINES=FILE cargo test -p rgopls lines_agree`,
  `record.sh sessions > FILE` 12,000 sessions of the gopls binary as a
  server, for `RGOPLS_SESSIONS=FILE cargo test -p rgopls sessions_agree`,
  and `record.sh settings > FILE` what gopls's `Options.Set` does with
  100,000 sets of settings, for
  `RGOPLS_SETTINGS=FILE cargo test --release -p rgopls settings_agree`.
  It needs the `go` command and the module proxy, and nothing in the
  gate runs it.

Compatibility is the product. Behaviour that an editor or a user can observe
(command-line flags, LSP requests and responses, settings, exit codes) follows
gopls, and a deliberate difference is written down in the `CLAUDE.md` of the
directory that implements it.
