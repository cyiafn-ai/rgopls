# xtask/src

- `main.rs` parses the command and dispatches. Failures are plain messages
  printed to stderr with a non-zero exit code.
- `gate.rs` defines what the gate runs: `guard` (static checks) and `check`
  (static checks, then the cargo steps in `CARGO_STEPS`).
- `git.rs` holds the repository-state rules: hooks installed, no work on
  `main`, and the index, working tree and pushed commit agreeing.
- `process.rs` runs cargo and git. It removes environment variables such as
  `RUSTFLAGS` that could loosen a check from outside the repository.
- `workspace.rs` lists every file in the checkout, relative to the root. The
  checks read the repository only through it.
- `lexer.rs` is a small Rust lexer shared by the checks, so that comments and
  string contents are never mistaken for code.
- `checks/` holds the static checks, one per file.

Errors are `String`s on purpose: every failure here ends as a message for the
person or agent at the terminal, and nothing branches on the kind of error.
