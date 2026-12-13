# Full gate

`cargo xtask check` is everything a commit must pass: the static checks, then
`cargo fmt --check`, `cargo clippy` with warnings denied, `cargo test` and
`cargo doc`, for the whole workspace. The git hooks and CI run this command.

## Sub-features

- Refuses to run until the git hooks are installed.
- Runs the steps in order and stops at the first one that fails. The exit
  code is 1 and the last line of stderr names the cargo command that failed.
- Exits with 0 when every step passes.
- Runs the cargo steps with the `go` command of Go 1.27.0 first in `PATH`,
  wherever the installed `go` keeps that release, so the marker tests that
  `crates/rgopls/passing.txt` lists run with the Go they were written for.
  A listed test that fails breaks the test step.

## How to get to it (user POV)

- A contributor runs `cargo xtask check`.
- `git commit` and `git push` run it through the hooks. That entry point is
  driven in `git-hooks.md`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, in a run where no recipe has
installed the hooks yet. Otherwise start a new run for the `no-hooks` capture.

```sh
$C capture "$RUN" full-gate-no-hooks -- cargo xtask check
$C capture "$RUN" full-gate-install-hooks -- cargo xtask install-hooks
$C capture "$RUN" full-gate-clean -- cargo xtask check
```

- Expected for `no-hooks`: exit code 1, stderr says the git hooks are not
  installed and names `cargo xtask install-hooks`.
- Expected for `install-hooks`: exit code 0.
- Expected for `clean`: exit code 0, and stdout holds a `test result: ok`
  line for each crate.

Break one step at a time. Each block ends by restoring the sandbox.

```sh
REPO=$($C sandbox "$RUN")
RESTORE='git reset --quiet --hard && git clean --quiet -fd'

printf 'fn  unformatted( ){}\n' >> "$REPO/crates/rgopls/src/main.rs"
$C capture "$RUN" full-gate-fmt-fails -- cargo xtask check
$C capture "$RUN" full-gate-fmt-restore -- sh -c "$RESTORE"

printf '\nfn first(items: &[u32]) -> u32 {\n    items[0]\n}\n' >> "$REPO/crates/rgopls/src/main.rs"
$C capture "$RUN" full-gate-clippy-fails -- cargo xtask check
$C capture "$RUN" full-gate-clippy-restore -- sh -c "$RESTORE"

sed -i "s/== Some(' ')/== Some('M')/" "$REPO/xtask/src/git.rs"
$C capture "$RUN" full-gate-test-fails -- cargo xtask check
$C capture "$RUN" full-gate-test-restore -- sh -c "$RESTORE"

sed -i 's|^definition/return.txt$|&\ndefinition/standalone.txt|' "$REPO/crates/rgopls/passing.txt"
$C capture "$RUN" full-gate-listed-fails -- cargo xtask check
$C capture "$RUN" full-gate-listed-restore -- sh -c "$RESTORE"

sed -i '1a //! See [`Missing`].' "$REPO/crates/rgopls/src/main.rs"
$C capture "$RUN" full-gate-doc-fails -- cargo xtask check
$C capture "$RUN" full-gate-doc-restore -- sh -c "$RESTORE"

$C capture "$RUN" full-gate-clean-again -- cargo xtask check
```

- Expected for each `-fails` capture: exit code 1, and the last line of
  stderr names the step: `cargo fmt --all --check`, `cargo clippy`,
  `cargo test` and `cargo doc`, in that order.
- Expected for `listed-fails`: exit code 1, stdout says
  `definition/standalone.txt is listed and fails`, and the last line of
  stderr names `cargo test`. It also shows that the listed tests ran with
  Go 1.27 although an older `go` may be first in the `PATH` of the run:
  with an older one the test says `the go that is first in PATH`.
- Expected for `clean-again`: exit code 0.

## Gotchas

- `git reset --hard` keeps `core.hooksPath`, so the hooks stay installed for
  the rest of the run.
- The test-step break edits `is_fully_staged` in `xtask/src/git.rs`. If that
  function changes, pick another behaviour that a test pins and update this
  recipe.
- The gate asks the installed `go` for Go 1.27.0
  (`GOTOOLCHAIN=go1.27.0 go env GOROOT`). The first run on a machine
  downloads that release; without a `go` command of Go 1.21 or later, or
  without a way to download, the gate fails with `cannot find go1.27.0
  with the go command`.
- The listed-test break adds a test that needs hover. Once rgopls passes
  `definition/standalone.txt`, pick another test that fails.
- The gate removes `RUSTFLAGS` and similar variables before it calls cargo, so
  an environment that sets them rebuilds once here.
