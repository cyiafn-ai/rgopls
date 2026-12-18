# rgopls

A drop-in replacement for gopls, the Go language server, written in Rust on
the standard library alone. "Drop-in" means editors cannot tell the difference:
same command line, same LSP behaviour, same configuration.

These rules bind every agent and every human. `AGENTS.md` points here.

## Working style

Run every non-trivial task under the `poteto-mode` skill. Load it before you
start, restate the goal, follow the playbook it matches to the task, and
report with evidence. The rules below add to the skill and win where they are
stricter:

- `cargo xtask check` is part of the verification step of every playbook that
  changes a file.
- A change to behaviour a user can observe is also proven with the
  `verify-rgopls` skill, and updates that skill's feature map in the same
  change.
- The skill's "Opening a PR" playbook ends with rule 8 here: you merge the
  pull request yourself, with a squash merge, once CI is green.

- Before the work, read `docs/context/README.md` and the notes it points to
  for what you will touch; before the pull request, update them (rule 10).

If your harness does not have the skill, follow this file alone and say so in
your report.

## Rules

1. **The gate decides.** `cargo xtask check` must pass before every commit.
   The git hooks run it on commit and on push, and CI runs it again on every
   pull request and on `main`. CI is the backstop, not the gate: a commit that
   fails there should never have been made. Never use `--no-verify`, never
   change `core.hooksPath`, never weaken a hook or the workflow.
2. **No escape hatches.** No `#[allow]` or `#[expect]`, no `unsafe`, no
   `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `unreachable!`
   outside tests, no `#[ignore]`, no `#[rustfmt::skip]`, no deferral comments.
   When a lint or check fires, change the code until it is satisfied.
3. **The bar only goes up.** Do not relax a lint in `Cargo.toml`, a threshold
   in `clippy.toml`, a limit or rule in `xtask/`, or a hook, and do not add to
   `approved-dependencies.txt`, without the project owner's explicit approval
   in the conversation. Ask first, and wait. Tightening needs no approval.
4. **Write it once.** Before writing a function, type or constant, search for
   one that already does the job, and use or generalise it. The gate catches
   copied blocks and renamed copies; the rule also covers what it cannot see,
   such as the same idea implemented two different ways.
5. **Leave the campsite better.** In every change, improve the code you touch:
   clearer names, dead code removed, a helper extracted, a module split. When a
   new requirement no longer fits the existing design, refactor the design in
   the same change instead of bolting the new case on. Nothing here is frozen
   because it already works.
6. **Keep context local.** Every directory with sources has a `CLAUDE.md`.
   Read the ones on your path, from this file down, before you edit. In the
   same commit as any change that adds, removes, renames or repurposes a file,
   update the `CLAUDE.md` beside it. See "Context files" below.
7. **Standard library only.** If you believe an external crate is unavoidable,
   stop and ask the project owner, explaining what you need and why std cannot
   do it. This includes dev-dependencies, build-dependencies and tools.
8. **Everything lands through a pull request.** Never commit on or push to
   `main`. Work on a branch, push it, and open a pull request against `main`.
   The ruleset on `main` asks for one approval, and the owner's standing
   instruction is that agents use the admin bypass instead of waiting for
   one. Squash-merge your own pull request once the `gate` check is green on
   its head commit, and never while that check is red or still running.
   GitHub deletes the branch.
9. **Performance is a feature.** A language server is judged on latency and
   memory. Borrow instead of cloning, avoid allocation on hot paths, pick data
   structures deliberately, and measure before and after any optimisation.
10. **Keep the project's context in the repo.** `docs/context/` holds the
    plan, the facts about gopls and Go, the decisions, the proof records and
    the traps that sessions have learned. Read `docs/context/README.md` and
    the notes on your path before you start. When you learn a fact, make a
    decision, hit a trap or change the plan, update the note for that subject
    in the same pull request, or add a note and its line in the README. Write
    nothing personal about anyone.

## Commands

```sh
cargo xtask install-hooks   # once per clone (Claude Code sessions do it automatically)
cargo xtask check           # the whole gate: static checks, fmt, clippy, tests, docs
cargo xtask guard           # only the static checks; fast
```

## Layout

- `crates/` holds the product and its test support, one crate per concern.
  Every directory under it is a workspace member, and its `CLAUDE.md` says
  what it is for. `crates/rgopls/` is the language server binary.
- `third_party/gopls/` holds test data copied from upstream gopls, with its
  licence. It is read-only: see its `README.md`.
- `third_party/xmod/` holds the test data of Go's `go.mod` parser, under
  the same rules.
- `third_party/go/` holds the tests of Go's `go/parser`, `go/printer`,
  `go/format` and `go/constant` and two test files of `go/types`, under
  the same rules.
- `docs/context/` holds the project's context: the plan, gopls and Go facts,
  decisions, proof records and traps, one note per subject, indexed by its
  `README.md`. Rule 10 says how it is kept.
- `xtask/` is the gate: the static checks and the commands the hooks run.
- `.githooks/` holds the tracked `pre-commit` and `pre-push` hooks.
- `.github/workflows/` holds CI. `gate.yml` runs `cargo xtask check` with
  plain shell steps and no actions.
- `.claude/` holds Claude Code settings: one hook installs the git hooks at
  session start, another blocks commands that would bypass them.
  `.claude/skills/verify-rgopls/` is the skill that drives the real binary,
  `cargo xtask` and the hooks in a sandbox, with one recipe per user-facing
  feature.
- `Cargo.toml` owns the lint levels for the whole workspace; `clippy.toml`
  owns the lint thresholds; `rustfmt.toml` the formatting; `rust-toolchain.toml`
  the pinned compiler, which tracks the latest stable release.
- `approved-dependencies.txt` lists the external crates the owner has
  approved. It is empty.

## Context files

A `CLAUDE.md` is the briefing for one directory. It says what the directory is
for, gives one line for each file and subdirectory in it, and records the
decisions and invariants that the code alone does not show. It is not a
changelog and does not repeat what a parent `CLAUDE.md` says.

The gate enforces the mechanical part: every directory with Rust sources or a
`Cargo.toml` has one, it names each Rust file and source subdirectory beside
it in backticks, and every path it names in backticks exists. Keeping the
prose true is your job.
