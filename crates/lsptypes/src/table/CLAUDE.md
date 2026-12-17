# crates/lsptypes/src/table

Every Go type that the parameters of a request of gopls v0.24.0 are made
of, and the answers of an editor to gopls's own calls, and every field. All files are written by the Go program in the
crate's `tools/gofixtures` with `-tables`, from gopls's own types by
reflection. Never edit them: the crate's `CLAUDE.md` says how to write
them again.

- `mod.rs` declares the parts and has `TYPES`, `FIELDS` and `ROOTS`: the
  70 types that parameters are decoded into, by the name Go gives them,
  the 5 that answers are decoded into, by `Client.` and the name
  of the method of gopls's client that asks, and three for what the
  `go` command prints: `Go.Env`, the `map[string]string` that takes the
  output of `go env -json`, `Go.List`, a package of `go list -json`,
  and `Go.ListM`, a module of `go list -m -json`, and four for the
  data of a code action and its commands: `Data.Command`, the `protocol.Command` that
  `codeAction/resolve` reads out of it, and `Args.ApplyFix`, the
  arguments of `gopls.apply_fix`, `Args.LSP`, those of `gopls.lsp`,
  and `Args.Source`, the struct that `workspace/executeCommand` reads
  the last argument of a command into.
- `types_0.rs`, `types_1.rs`, `types_2.rs` and `types_3.rs` hold the 430
  types, 128 to a file. A type is named by its place, counted through
  the files. Each has the name Go prints for it in an error, and its
  shape.
- `fields_0.rs` and `fields_1.rs` hold each pair of a member name and a
  type once, in order, 400 to a file. A struct names its fields by their places in there, in the
  order Go declares them, with the fields of embedded structs among
  them as Go's `encoding/json` sees them.

The files are in parts because a file here has at most 500 lines.
