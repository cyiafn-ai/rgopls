# Command line

The `rgopls` binary reads its arguments as gopls does: the same commands
and flags, the same help, the same errors and exit codes. Of the commands
only `serve` runs, which the language server feature covers.

## Sub-features

- `-h`, `-help` and `<command> -h` print the help of gopls on stdout and
  exit with 0. The text is the file of that command in
  `third_party/gopls/cmd/usage/` (`usage.hlp` for the root command), byte
  for byte. It says `gopls`, not `rgopls`.
- `-v -h` adds the commands for internal use: `usage-v.hlp`.
- `help`, `help <command>` and `help remote <subcommand>` print the same
  help. A command that does not exist is an error.
- A mistake in the arguments prints `gopls...: <what is wrong>` and how to
  call the command on stderr, and exits with 2: an unknown flag or
  command, a flag without its value, a value that does not fit, a flag
  placed before or after the command it belongs to.
- Where gopls would run a command, `rgopls` prints
  `rgopls: the command '<path>' is not built yet` on stderr and exits
  with 1. With no arguments the command is `gopls serve`, which runs: see
  [Language server](./language-server.md).
- Output that cannot be written does not change the exit code.

## How to get to it (user POV)

- A contributor runs `cargo run -p rgopls -- <arguments>`.
- An editor starts the release binary, `target/release/rgopls`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`.

```sh
U=third_party/gopls/cmd/usage
$C capture "$RUN" command-line-cargo-run -- sh -c "cargo run --quiet --locked -p rgopls -- -h | cmp - $U/usage.hlp"
$C capture "$RUN" command-line-release-build -- cargo build --quiet --locked --release -p rgopls
$C capture "$RUN" command-line-help -- sh -c "target/release/rgopls -h | cmp - $U/usage.hlp"
$C capture "$RUN" command-line-help-verbose -- sh -c "target/release/rgopls -v -h | cmp - $U/usage-v.hlp"
$C capture "$RUN" command-line-help-serve -- sh -c "target/release/rgopls serve -h | cmp - $U/serve.hlp"
$C capture "$RUN" command-line-help-command -- sh -c "target/release/rgopls help remote sessions"
$C capture "$RUN" command-line-help-nonesuch -- target/release/rgopls help remote nonesuch
$C capture "$RUN" command-line-unknown-flag -- target/release/rgopls serve --unknown-flag
$C capture "$RUN" command-line-misplaced-flag -- target/release/rgopls version -v
$C capture "$RUN" command-line-bad-value -- target/release/rgopls -listen.timeout=soon
$C capture "$RUN" command-line-not-built -- target/release/rgopls version
$C capture "$RUN" command-line-full-stdout -- sh -c 'target/release/rgopls -h > /dev/full'
```

- Expected for `cargo-run`, `help`, `help-verbose` and `help-serve`: exit
  code 0 and no output, because `cmp` found no difference.
- Expected for `release-build`: exit code 0.
- Expected for `help-command`: exit code 0, stdout starts with
  `print information about current gopls sessions`, stderr is empty.
- Expected for `help-nonesuch`: exit code 2, stdout is empty, stderr starts
  with `gopls: no such subcommand: remote nonesuch`.
- Expected for `unknown-flag`: exit code 2, stderr starts with
  `gopls serve: flag provided but not defined: -unknown-flag`.
- Expected for `misplaced-flag`: exit code 2, stderr starts with
  `gopls version: flag -v must be placed before subcommand version (after gopls)`.
- Expected for `bad-value`: exit code 2, stderr starts with
  `gopls serve: invalid value "soon" for flag -listen.timeout: parse error`.
- Expected for `not-built`: exit code 1, stdout is empty, stderr is
  `rgopls: the command 'gopls version' is not built yet`.
- Expected for `full-stdout`: exit code 0, stdout and stderr empty.

To compare with gopls itself on any argument list, build it outside the
sandbox with
`GOTOOLCHAIN=go1.27.0 GOBIN=<dir> go install golang.org/x/tools/gopls@v0.24.0`
and run both with the same arguments. Run gopls in an empty directory.

## Gotchas

- The release profile sets `panic = "abort"` and fat LTO, so the release
  binary is a different build from `cargo run`. Drive both.
- `sh -c "a | cmp - file"` exits with the code of `cmp`. The exit code of
  `rgopls` in those lines is not judged; `help-command` judges it.
- gopls writes a daemon log and a cache when a command runs. `rgopls`
  writes neither, so the sandbox stays clean.
