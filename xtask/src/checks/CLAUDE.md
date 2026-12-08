# xtask/src/checks

The static checks: the rules clippy and rustc cannot express. Each check is a
pure function from repository contents to `Violation`s, so it can be tested on
strings without touching the disk.

- `mod.rs` defines `Violation`, lexes every Rust file once, runs each check
  and sorts the result. It also holds the test helpers the checks share.
- `escape_hatches.rs` bans dodging the gate from source code: lint-level
  attributes, skipped tests or formatting, compiled-out code, `include!`, and
  deferral comments.
- `duplicates.rs` finds code written twice: copied blocks of at least
  `MIN_COPIED_TOKENS` identical tokens, and twin functions whose bodies differ
  only in local names and literal values.
- `manifests.rs` protects the lint and dependency policy: no relaxed lint in
  any `Cargo.toml`, every crate inherits the workspace lints, and `Cargo.lock`
  holds only local crates and approved dependencies.
- `tooling.rs` keeps tool configuration at the repository root and keeps
  compiler flags out of cargo's configuration.
- `context.rs` requires a current `CLAUDE.md` in every source directory.
- `size.rs` caps the length of a Rust file.

To add a check, add a module with a `scan` function and tests, call it from
`run` in `mod.rs`, and describe it here. A check reports where the problem is
and what to do about it, because its reader is usually an agent deciding what
to change next.
