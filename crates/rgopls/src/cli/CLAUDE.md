# crates/rgopls/src/cli

The command line of gopls, up to the point where a command runs: gopls's
`internal/cmd` files `harness.go`, `normalize.go`, `subcommands.go` and
the help of `cmd.go` and `info.go`, with the part of Go's `flag` package
they use. A flag that is a length of time is read by the `duration`
module of the crate.

- `mod.rs` is `decide`: the first half of gopls's `Main`. It returns the
  command to run with its flags and arguments, or an `Exit`: the text for
  the standard output and the standard error, and the exit code. It also
  has `parseFlags` with its hints for a flag in the wrong place, the
  `help` command and the choice of a subcommand of `remote`.
- `command.rs` is what a command and a flag are: `Command`, `Flag`, `Kind`.
- `table/` is every command gopls has, written by a program from gopls.
- `normalize.rs` is gopls's `normalize`: it finds the command and sorts
  the arguments into flags of the root command and arguments of the
  command, without reading a value.
- `flags.rs` is `flag.FlagSet.Parse`: `parse` reads the flags a list
  starts with, in order, and stops at the first that fails.
- `help.rs` is `printCommandHelp`, `printHelp` and `printFlagDefaults`.
- `tests/` compares all of it with gopls.

Decisions:

- Nothing here prints or exits. `decide` returns text and a code, so the
  tests compare it with gopls in process, thousands of lists a second.
- The help says `gopls`, not `rgopls`, as do the errors: the output is
  the same byte for byte.
- Flags are read in order and the first failure ends the reading, so
  `-v -h` prints the verbose help and `-h -v` does not.
- `gopls help` after flags of the root command shows their values as the
  defaults (`-v help` says `verbose output (default true)`), because gopls
  describes its flags again after it has set them. `help::help` takes the
  flags given for that.
- gopls takes the profiles of `-profile.*` around the command. That is
  part of running a command and is not here. `not_built` is the exit of
  a command that meets a flag, or of a command, that is not built.
- `flag.UnquoteUsage` lets a back quote in a flag's help name its value.
  No flag of gopls has one, so `help.rs` does not look, and the recorder
  refuses to write a table for a gopls that has one.
- In `normalize`, the hint for a flag of `serve` before another command
  always names `serve`. gopls searches all commands for the flag, and
  `serve` is the first.
- gopls also has a hint for a flag that belongs to a command below the
  one that got it, and a way for a command's help to leave out its flags.
  Neither can happen in v0.24.0: the commands under `remote` have no
  flags, and `vulncheck`, whose help prints none, has none. So neither is
  here, and the recorder refuses to write a table once the second can.
