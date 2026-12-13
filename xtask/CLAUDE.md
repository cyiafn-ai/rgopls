# xtask

The quality gate. The git hooks run it on every commit and push, and CI runs
the same `cargo xtask check` on every pull request and on `main`, so the two
can never disagree about what passes.

- `Cargo.toml` inherits everything from the workspace and has no dependencies.
- `src/` holds the code.

## Commands

- `cargo xtask check` runs the whole gate: the static checks, then
  `cargo fmt --check`, `cargo clippy` with warnings denied, `cargo test` and
  `cargo doc`, all for the whole workspace. It fails if the hooks are not
  installed. The cargo steps run with the `go` command of Go 1.27.0
  first in `PATH`: the gate asks the installed `go` where that release
  is (`GOTOOLCHAIN=go1.27.0 go env GOROOT`), which downloads it once per
  machine and per CI run. The owner approved that download on
  2026-12-13; it is what lets the gate run gopls's marker tests that
  `crates/rgopls/passing.txt` lists, whose expected output is for that
  release. A machine without a `go` command of Go 1.21 or later fails
  the gate there.
- `cargo xtask guard` runs only the static checks.
- `cargo xtask install-hooks` points `core.hooksPath` at `.githooks/`.
- `cargo xtask hook pre-commit` and `cargo xtask hook pre-push` are what the
  hooks call. They add the repository-state rules: no commits on or pushes to
  `main`, and the tree being checked must be exactly the tree being committed
  or pushed, so stage or stash everything first.

## Working on the gate

The gate is held to its own rules: it lints, tests and scans itself. Every
check has tests for what it must catch and what it must leave alone; add both
when you change one. Loosening a check, a limit or a hook needs the project
owner's explicit approval.
