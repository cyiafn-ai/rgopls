---
name: verify-rgopls
description: Prove a change to rgopls on the real command line (the rgopls binary, cargo xtask, the git hooks) and keep the evidence. Use before reporting a behaviour change as done, and when a user-facing feature is added, changed or removed.
---

# Verify rgopls

Drive rgopls the way its users do, and keep the proof. Its users are editors,
which start the `rgopls` binary, and contributors, who run `cargo xtask` and
`git commit`. All of it is command line.

`features/README.md` maps each user-facing feature to a recipe. Read it, then
follow the feature file that matches your change. A change that touches no
mapped feature still runs "Launch" and one drive of the nearest feature.

`rgopls` reads its command line as gopls does and speaks LSP over stdio:
it runs a session from `initialize` to `exit`, tells the editor the
errors of types in the packages of a folder, and of the questions about
Go code it answers these requests: the folding ranges, the selection ranges,
the document symbols, the formatting and the highlights of a file,
the definition, the type definition, the implementations, the completions, the renamings and the code actions at a place with the edits of some of them, the references to what a place names, the semantic tokens of a file, the workspace symbols of a query, the inlay hints of a file and
the hover of a `return`, of an expression that is no name, of a
constant expression, of a clause of a type switch and of a
variable, a field, a function, a method, a constant, a label, a type,
a built-in or a package.
With `-mcp.listen` it also serves the tools `go_workspace` and
`go_search` over MCP beside the editor's session.
That is the primary surface. `scripts/lsp.sh` plays a file of messages to a server
and prints what it sends, and `scripts/lsp-same.sh` plays one file to
rgopls and to the real gopls and compares.
`scripts/lsp-rewrite.sh` plays one file to several servers and rewrites
a file on disk in the middle of each session.
`scripts/cli-same.sh` does the same for one command line. A change that
adds a capability adds a feature file for it, with a session file under
`sessions/` and a comparison against gopls on that session.

## Launch

```sh
C=.claude/skills/verify-rgopls/scripts/control.sh
RUN=$($C start)
```

`start` snapshots the working tree, uncommitted files included, into a
sandbox under the system temporary directory. The sandbox is its own git
repository on a branch named `work`, with a bare remote named `origin`
beside it. Nothing you drive touches your checkout, so runs can overlap.
There is no server to wait for: the sandbox is ready when `start` prints the
run name. The first cargo command in a sandbox builds from scratch, in a few
seconds.

## Doctor

```sh
$C doctor "$RUN"
```

Read-only. It fails if the sandbox is gone, if the checkout changed since
`start` (the snapshot is stale, so start a new run), or if `rustc` is not the
version `rust-toolchain.toml` pins. Run it before the first drive and
whenever a result surprises you.

## Drive

```sh
$C capture "$RUN" <label> -- <command>
```

`capture` runs one command inside the sandbox repository and exits with that
command's exit code. To prepare a drive, edit files under
`$($C sandbox "$RUN")`. A command that needs a shell feature such as a
redirect goes through `sh -c '...'`.

## Evidence

Each `capture` writes `target/verify/<run>/evidence/<label>.txt` in your
checkout: the command, its exit code, stdout and stderr. Name the label after
the feature and the entry point.

- Use the commands a user types. No test-only entry points.
- Capture the action and the state it leaves behind: after a commit, the log;
  after a push, the remote's refs.
- An expected failure is proof only with its exit code and its message.
- Take expected values from their source, such as the version in `Cargo.toml`.
- Report an entry point you could not drive, with the command and the reason.
  A different entry point does not stand in for it.

## Cleanup

```sh
$C cleanup "$RUN"
```

Removes the sandbox this run created and nothing else. The evidence stays in
`target/verify/<run>/evidence/`. Clean up after a failed drive too.

## Keeping the map current

The change that adds, changes or removes user-visible behaviour updates the
matching file in `features/` and its line in `features/README.md`, and runs
the changed recipe. Do not weaken a recipe to make it pass: record what
failed under "Gotchas" and fix the product.
