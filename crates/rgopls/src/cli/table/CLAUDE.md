# crates/rgopls/src/cli/table

Every command of gopls v0.24.0 with its help text and its flags. Both
files are written by `../../../tools/gofixtures/record.sh table`, which
asks gopls's own code. Never edit them: to move to another gopls, change
the version in that script and run it.

- `mod.rs` declares the two modules.
- `commands.rs` has `ROOT`, the gopls command with every command under
  it, `SERVE`, the command that runs when none is named, and `VERBOSE`,
  the start of the root command's help under `-v`.
- `flags.rs` has each flag once, and the list of flags of each command,
  in the order of the flags' names, which is the order of the help.

The help of a command is its `detail`, then its flags, then its `tail`. The commands under `remote` are listed in
`detail` already, as gopls's `tabwriter` lays them out.
