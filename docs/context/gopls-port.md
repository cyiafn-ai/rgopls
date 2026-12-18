---
name: gopls test port and TDD plan
description: Read before working on the gopls test port, the marker runner or any rgopls feature
---

- Ask (the owner, 2026-12-08): port all current gopls tests first, then implement rgopls test-first; performance and resource usage are key. Runs autonomously over many PRs in thread "Port gopls tests and build rgopls via TDD".
- Plan doc: [plan.md](plan.md) in this folder (phases 0 to 8, tests-first rules, perf design rules). It was first kept as a private claude.ai artifact.
- Progress, next steps and per-crate facts: see port-progress.md.
- Upstream pin: module golang.org/x/tools/gopls v0.24.0 (zip from proxy.golang.org; go.googlesource.com and github.com/golang are blocked by the proxy). Expected output targets go1.27.0; fetch it with `GOTOOLCHAIN=go1.27.0 go version` (container has go1.24.7). Reference gopls builds with `GOTOOLCHAIN=go1.27.0 GOBIN=<dir> go install golang.org/x/tools/gopls@v0.24.0` in about a minute. x/tools sources (txtar, internal/expect, jsonrpc2) land in `$(go env GOMODCACHE)/golang.org/x/tools@v0.51.1-*`; x/mod in `golang.org/x/mod@v0.41.0`; Go std sources with tests in `$(go env GOMODCACHE)/golang.org/toolchain@v0.0.1-go1.27.0.linux-amd64/src`.
- Suite size: 408 marker txtar tests (vendored in `third_party/gopls/marker/testdata`, PR 5), 107 integration test files (27k lines Go), 114 unit test files (16k lines).
- Tests-first rules agreed in the plan: runner drives the real binary over LSP stdio; a test counts as ported once reference gopls passes it under the Rust runner; `passing.txt` pass list, gate fails on a listed failure and on an unlisted pass; no upstream test file is edited.
- Best proof found so far: differential testing against real Go 1.27. Write a small Go program that records Go's answer for thousands of mutated inputs, compare in a Rust test gated on an env var, commit the generator (see `crates/json/tools/gofixtures`). It caught that Go 1.27's encoding/json (v2 internals) words errors and offsets differently from the v1 `_test.go` tables. Port behaviour from the running Go 1.27, not from old test tables.
- Gate gotchas: see gate-gotchas.md.
- Subagents: on 2026-12-08 the Agent tool refused `isolation: worktree`, and then the auto-mode classifier denied two of four parallel subagent launches ("Undermining Oversight"); one that did run (gosyntax scanner, PR 7) did good work in a manual worktree under /home/claude/wt. Do not retry parallel launches without the owner's say-so; the worker process also restarted twice mid-run and killed a running subagent.
- Branches: the session's designated branch was used for PR 5; later PRs use new `claude/<topic>-<timestamp>` branches from origin/main. A follow-up branch can start from an unmerged branch tip; after the squash merge, `git stash`, `git reset --hard origin/main`, `git stash pop` keeps it to one commit.
