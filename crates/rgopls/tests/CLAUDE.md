# crates/rgopls/tests

Tests that run the built `rgopls` binary, as upstream's integration tests
of `internal/cmd` run gopls.

- `help.rs` is gopls's `help_test.go`: `TestHelpFiles` and
  `TestVerboseHelp` compare `<command> -h` with the files of
  `third_party/gopls/cmd/usage/`, and `TestHelpTree` walks `gopls help`
  down the commands. It also checks what the binary says where gopls
  would run a command.

`bug.hlp` there has no command: gopls v0.24.0 has no `bug` command and
its own test never reads the file.
