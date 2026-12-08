# crates/rgopls

The language server: the `rgopls` binary that editors start in place of gopls.

- `Cargo.toml` inherits everything from the workspace. It has no dependencies
  and must stay that way unless the project owner approves one.
- `src/` holds the code.

Compatibility is the product. Behaviour that an editor or a user can observe
(command-line flags, LSP requests and responses, settings, exit codes) follows
gopls, and a deliberate difference is written down in the `CLAUDE.md` of the
directory that implements it.
