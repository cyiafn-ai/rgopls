# Static checks

`cargo xtask guard` scans the repository for what the compiler and clippy
cannot see, and fails with one line per violation.

## Sub-features

- A clean tree prints nothing and exits with 0.
- Each violation prints on stderr as `path:line: [check] message`, sorted by
  path, followed by a count. The exit code is 1.
- Six checks: `escape-hatch`, `duplicate`, `manifest`, `tooling`, `context`
  and `size`. `xtask/src/checks/CLAUDE.md` says what each one rejects.

## How to get to it (user POV)

- A contributor runs `cargo xtask guard`.
- It is also the first step of `cargo xtask check` and of both git hooks.
  Those entry points are driven in `full-gate.md` and `git-hooks.md`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`.

```sh
$C capture "$RUN" static-checks-clean -- cargo xtask guard
```

- Expected: exit code 0, stdout and stderr empty.

Plant one violation for each check, then run the guard again:

```sh
REPO=$($C sandbox "$RUN")
mkdir "$REPO/crates/rgopls/src/planted"
cat > "$REPO/crates/rgopls/src/planted/mod.rs" <<'RUST'
//! One planted violation per source-level check.

#[allow(dead_code)]
fn first(items: &[u32]) -> u32 {
    // TODO: handle empty input
    let total = items.iter().map(|item| item * 2).filter(|item| *item > 10).sum::<u32>();
    let scaled = total * 3 + u32::try_from(items.len()).unwrap_or(0);
    if scaled > 100 { scaled - 100 } else { scaled + 7 }
}

fn second(values: &[u32]) -> u32 {
    let sum = values.iter().map(|value| value * 4).filter(|value| *value > 20).sum::<u32>();
    let result = sum * 5 + u32::try_from(values.len()).unwrap_or(1);
    if result > 200 { result - 200 } else { result + 9 }
}
RUST
seq 1 501 | sed 's|^|// line |' > "$REPO/crates/rgopls/src/planted/long.rs"
printf 'too-many-lines-threshold = 9999\n' > "$REPO/crates/rgopls/src/planted/clippy.toml"
sed -i 's/^todo = "deny"/todo = "allow"/' "$REPO/Cargo.toml"
$C capture "$RUN" static-checks-planted -- cargo xtask guard
```

- Expected: exit code 1, and stderr holds at least one line for each of
  `[context]`, `[duplicate]`, `[escape-hatch]`, `[manifest]`, `[size]` and
  `[tooling]`. `[escape-hatch]` appears for the `allow` on line 3 and for the
  deferral comment on line 5. `[duplicate]` names `second` as a copy of
  `first`.

Restore the sandbox and confirm it is clean again:

```sh
$C capture "$RUN" static-checks-restore -- sh -c 'git reset --quiet --hard && git clean --quiet -fd'
$C capture "$RUN" static-checks-clean-again -- cargo xtask guard
```

- Expected: exit code 0 for both, and no output from the guard.

## Gotchas

- The guard reads the files on disk, not the git index. Untracked files count.
- It skips `target/` at the repository root and `.git/`, and nothing else.
- A new check needs a planted violation here, in the same change.
