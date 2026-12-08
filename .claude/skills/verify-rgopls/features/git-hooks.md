# Git hooks

With the hooks installed, `git commit` and `git push` run the full gate and
enforce the repository-state rules: no work on `main`, and the tree that was
checked is the tree that is committed or pushed.

## Sub-features

- `cargo xtask install-hooks` sets `core.hooksPath` to `.githooks`.
- `git commit` is refused while any file is unstaged or untracked.
- `git commit` is refused on `main`.
- `git commit` on another branch runs the gate, then commits.
- `git push` runs the gate, then pushes.
- `git push` to `main` is refused.

## How to get to it (user POV)

- A contributor runs `cargo xtask install-hooks` once per clone, then uses
  `git commit` and `git push` as usual.
- A Claude Code session gets the hooks installed at session start.

## Driving it with control.sh

Preconditions: the baseline in `README.md`. The sandbox is on `work` and its
remote `origin` is an empty bare repository.

```sh
REPO=$($C sandbox "$RUN")
$C capture "$RUN" git-hooks-install -- cargo xtask install-hooks
$C capture "$RUN" git-hooks-path -- git config --get core.hooksPath

printf '\nprobe\n' >> "$REPO/README.md"
printf '\nprobe\n' >> "$REPO/AGENTS.md"
$C capture "$RUN" git-hooks-stage-one -- git add README.md
$C capture "$RUN" git-hooks-commit-unstaged -- git commit -m "probe"

$C capture "$RUN" git-hooks-stage-all -- git add -A
$C capture "$RUN" git-hooks-commit -- git commit -m "probe"
$C capture "$RUN" git-hooks-log -- git log -1 --format=%s

$C capture "$RUN" git-hooks-push -- git push origin work
$C capture "$RUN" git-hooks-push-main -- git push origin work:main
$C capture "$RUN" git-hooks-remote-refs -- git ls-remote origin

$C capture "$RUN" git-hooks-switch-to-main -- git checkout --quiet main
printf '\nprobe\n' >> "$REPO/README.md"
$C capture "$RUN" git-hooks-stage-on-main -- git add -A
$C capture "$RUN" git-hooks-commit-on-main -- git commit -m "probe on main"
$C capture "$RUN" git-hooks-restore -- sh -c 'git reset --quiet --hard && git checkout --quiet work'
```

- Expected for `path`: stdout is `.githooks`.
- Expected for `commit-unstaged`: exit code 1, stderr lists ` M AGENTS.md`.
- Expected for `commit`: exit code 0, stdout holds `test result: ok`, and
  `log` prints `probe`.
- Expected for `push`: exit code 0.
- Expected for `push-main`: exit code 1, stderr says pushing to `main` is not
  allowed.
- Expected for `remote-refs`: one line, for `refs/heads/work`. No `main`.
- Expected for `commit-on-main`: exit code 1, stderr says commits on `main`
  are not allowed.

## Gotchas

- This recipe leaves one extra commit on `work` in the sandbox. Run it last,
  or start a new run after it.
- The sandbox turns commit signing off. Signing is not part of this feature.
- In a Claude Code session, a hook blocks any command that contains
  `--no-verify` or changes `core.hooksPath`. That hook is not driven here,
  because it runs inside Claude Code and not in a shell.
