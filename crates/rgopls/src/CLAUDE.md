# crates/rgopls/src

- `lib.rs` is the library: everything the binary does, so that tests and
  benchmarks can call it.
- `main.rs` is the entry point. It hands the arguments to `cli::decide`,
  prints what comes back and exits with its code.
- `cli/` is the command line: which command an argument list runs, and
  the help and the errors that gopls prints instead of running one.

Give each concern its own module directory with its own `CLAUDE.md`, and
keep `main.rs` to argument handling and wiring.

Differences from gopls, all in `main.rs`:

- No command runs yet. Where gopls would run one, `rgopls` prints
  `rgopls: the command '<path>' is not built yet` on the standard error
  and exits with 1. This goes command by command as each is built.
- An argument that is not UTF-8 is read with replacement characters. Go
  keeps its bytes.
- gopls dies of `SIGPIPE` when its standard output is a closed pipe.
  `rgopls` exits with the code it had decided on. Both ignore every other
  failure to write.
