---
name: golist loads where no server can be asked (PR 94)
description: Read before wiring golist into the server (what to pass as Request::proxy) or changing summary.rs, modgraph.rs
---

Thread "Build package loading", 2026-12-09. PR 94 `feat(golist): list a workspace whose modules nobody can serve` (merged 2026-12-09, main 9ca5520). Decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md`, "Where no server can be asked".

What it answers: a go.work workspace that requires a module whose `go.mod` is not in the module cache, where GOPROXY is off or one `file://` directory without the file. Go lists such a workspace cleanly unless an import needs the graph (then the package error is `module lookup disabled by GOPROXY=off` or `reading file://...`, not rendered here: `NeedsGo::Download`). These are gopls's own marker workspaces (modules require each other at `v0.0.1`).

API: `Request::proxy: Proxy` (`Servers`, `Off`, `Dir(dir)`), read for a workspace alone. `Trouble::Unreachable`, `Refusal::Unreachable`, `Root::place`, `modcache::proxied`.

Server must: pass `Off` or `Dir` only when GOPROXY is exactly `off` or exactly one `file://` URL (clean absolute path, URL escapes decoded) and GONOPROXY and GOPRIVATE are empty (GOFLAGS empty as always). Anything else is `Servers`. One main module ignores the field.

Design points:
- Unreachable is no download: `Graph::downloads` stays false, `check_workspace` goes on. The trouble travels with the import (`Refusal::Unreachable`) and declines only when the second walk asks for the package, like a missing go.sum line. Reason: Go's module loader resolves every import, but the listing does not follow the imports of a package with a refused file name (`-x.go`), a case collision, or a file that does not parse.
- Go's order for the first graph error: main modules sorted by path, each module's require lines in file order for a workspace (sorted for one main module). It decides between a too-new go.mod (go stops) and a missing one (package error).
- A proxy dir that has the file is a download (declined), also where go would stop over its hash.

Proof: 614 seeds (work.txt 150, 19 new: 132 to 150), 139,994 edited records (seeds 804, 807 all; 805, 806 `-base work`), 45 of 48 breaks caught and 3 equivalent, marker loads 471 of 473 (1 Unpruned, 1 cgo), real workspace 227 packages equal, 48.6 ms against 72.3 ms warm go list, 7.3 against 31.6 MB, older cases within 0.07% of main.

Lessons:
- Seed files have no comments. A `# ...` line between two seeds becomes content of the previous seed's last file (it made `b.go` a syntax error and the seeds still "passed").
- Never record seeds while a random recording runs: both wipe `/tmp/rgopls-golist`. Kill the recording first.
- The first recording of 30,000 found both real faults (18 records). Break rounds then found 5 seeds the recordings only caught by chance.
- A recorder rule for "go went out" needs a trace. With a file proxy and a hash mismatch go keeps nothing, so the rule is from the files (`offers`): go stops and the proxy dir has a `.mod` the cache lacks, then Download is among the reasons.
- "Before" binaries for instruction counts must be built from current main in a worktree (`git worktree add --detach /tmp/base-main origin/main`, own `CARGO_TARGET_DIR`). An older binary showed a 0.4% to 2.2% rise that was not this change: PR 88 rewrote `gopath::is_clean` as a byte loop (was `split('/')`), 7.3 million more instructions on the no-module case. It is no slowdown: timed alone (scratch crate `/tmp/cleanbench`, workspace release profile) the loop takes 56.1 ns a call against 71.6 on 97-byte paths and 20.4 against 29.1 on 36-byte paths. Lesson: an instruction count compares two builds of the same code, not two ways to write a loop; time a function alone before calling a count a regression. PR 95 puts that in the briefing. I told the owner "slowdown" too early and corrected it.
- `/tmp/mat.py <tsv> <n> [-rust]` now understands `,proxy=` and `,work=`.

Next (order mine): the `is_clean` check above, `...` without modules, GOPATH packages, go < 1.17 (the last declined marker load), lax go.mod parsing, vendor, versioned and go.work replace, a cache of scanned directories.
