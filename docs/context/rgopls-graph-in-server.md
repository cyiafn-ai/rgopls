---
name: rgopls graph in the server (C2b)
description: Read before touching serve/packages.rs or building reloads after a change (C2b-2); what PR 93 keeps, says and leaves out
---

Lead thread. C2b-1 = PR 93 (branch `claude/graph-kept-179683203528003`; merge state in port-progress.md). Rules are in `crates/rgopls/src/serve/CLAUDE.md` ("The packages of a view"); this note keeps what is not there.

Built: `serve/packages.rs` (`Packages { graph, workspace, builtin, erring, lacking }`, `land` = gopls `Snapshot.load` after `packages.Load`, `reckon` = workspace packages again after a load, open or close, `narrowest`). Type 1 logs where not built: `rgopls: checking the types of packages is not built yet` (UNCHECKED: diagnose with workspace packages, or the fast pass for a changed open file whose narrowest package the view works on) and `rgopls: changes to the files of loaded packages are not built yet` (UNSETTLED: where gopls's clone would drop packages). The marker runner fails a test on any type 1 log.

C2b-2 (drop and reload stale packages) is built in PR 97: see rgopls-reload.md; the UNSETTLED log is gone. The random generator `dump/landedrandom.go` avoids what rgopls declines: lists that err or lack imports, list `modElsewhere` in folder `mod`, `go:build` texts for `work/` files. Lift each exclusion when its case is built.

gopls and go/packages facts met:
- go/packages falls back from the directory query to the file query only when the directory lists no package (or one erring package without Go files), and makes up a `command-line-arguments` package when `go list` returns nothing for a file. Roots of a `file=` query are packages with a Go file of the same base name.
- A missing import shows only when the `go` command lists the import as a nameless package.
- With an erring package, any change to a package clause and any file that comes or goes counts as a lost import: gopls asks for the erring package by ID.
- Every real package of an open file is a workspace package (golang/go#65801), also one from another module in a go.work view. So which package `narrowest` picks among several shows in no session yet: it has a direct unit test in `packages.rs`.
- A package of the folder's module that lies elsewhere is a workspace package. Without GOWORK in `go env`, gopls decides by files in the folder, not by modules.
- In a go.work folder a file with any `//go:build` line gets a view of its own.
- A `command-line-arguments` package that lands through a non-standalone load of another file is not standalone, and its file is never asked about again.

Test and recorder lessons:
- The stand-in `go` of the unit tests has only its own directory in PATH: no `cat`, use shell builtins. It prints `listing` only for queries ending in `builtin`, `named` for a `.go` file.
- `$sync` is answered before the fast pass of a round: sleep 300 ms before it when a test needs the fast pass. `didSave` has an effect only when the overlay differed from disk.
- `sessions_agree` panics with `Some(N)` when a filtered recording fully agrees (it asserts more than 12,000 records): that is a pass.
- `record.sh landed` records 5,000 random sessions with listed packages (about 1,000 in 3 minutes); seeds alone with `-sessions=0 -about=landed`.
- Background shell jobs only advance while a foreground command runs: wait in a foreground loop.
- A table type in a test (`[(String, [usize; 2], usize); 2]`) trips `type_complexity`: name it or build with `vec!` and no annotation.

Proof: 30 seeds (`landed.tsv`), 4,023 random sessions equal; 83 of 85 breaks caught (`reckon.empty` is a speed return, `seek.mark` see above). Measured with a stand-in go (200 packages): load 18.3 ms against 33.9, change 91 µs against 753, 16 MB against 137 MB. Speed idea not done: `Listed::of` walks every package per orphan pass and `is_beside` stats every directory of the graph.

After C2b-2: `textDocument/foldingRange` and the first names in `passing.txt` (needs the owner's answer on fetching Go 1.27 in the gate), then `golist` in place of the real `go list`.
