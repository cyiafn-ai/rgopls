# crates/rgopls

The language server: the `rgopls` binary that editors start in place of gopls.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes
  text as Go does in error messages. For tests only, `recorded` compares
  with what gopls answered and `goregexp` matches the patterns of gopls's
  own tests. A dependency from outside the workspace needs the project
  owner's approval.
- `src/` holds the code: a library, and a binary that is a thin shell
  around it.
- `tests/` holds the tests that run the built binary.
- `tools/gofixtures/` asks gopls itself. `record.sh` builds gopls v0.24.0
  and a recorder inside a copy of the gopls module, because the recorder
  calls gopls's internal `cmd` package: `cmd/rgopls_decide.go` is added
  to that package and `dump/main.go` is the program. `record.sh table`
  writes the command table in `src/cli/table/`, `record.sh seeds` the
  answers the gate compares with, and `record.sh all > FILE` the answers
  for 30,000 more argument lists, for
  `RGOPLS_LINES=FILE cargo test -p rgopls lines_agree`. It needs the `go`
  command and the module proxy, and nothing in the gate runs it.

Compatibility is the product. Behaviour that an editor or a user can observe
(command-line flags, LSP requests and responses, settings, exit codes) follows
gopls, and a deliberate difference is written down in the `CLAUDE.md` of the
directory that implements it.
