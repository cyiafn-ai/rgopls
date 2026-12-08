# crates/rgopls/src

- `lib.rs` is the library: everything the binary does, so that tests and
  benchmarks can call it.
- `main.rs` is the entry point. It hands the arguments to `cli::decide`,
  serves the editor if they ask for that, prints what is left to print
  and exits with the code.
- `cli/` is the command line: which command an argument list runs, and
  the help and the errors that gopls prints instead of running one.
- `serve/` is the server on the standard streams: the session from
  `initialize` to `exit`.
- `settings/` is the settings an editor sends: what gopls keeps for
  each, and which it refuses in which words.
- `duration.rs` is Go's `time.ParseDuration`, with its three errors,
  and `Duration.String`. A flag and a setting can be a length of time.

Give each concern its own module directory with its own `CLAUDE.md`, and
keep `main.rs` to argument handling and wiring.

Differences from gopls, all in `main.rs`:

- Only `serve` runs, and with no command the server runs too, as in
  gopls. Where gopls would run another command, `rgopls` prints
  `rgopls: the command '<path>' is not built yet` on the standard error
  and exits with 1. This goes command by command as each is built.
- An argument that is not UTF-8 is read with replacement characters. Go
  keeps its bytes. The same goes for the path of the program that a
  handshake reports.
- gopls dies of `SIGPIPE` when its standard output is a closed pipe.
  `rgopls` exits with the code it had decided on. Both ignore every other
  failure to write.
