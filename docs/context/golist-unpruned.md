---
name: golist main modules older than Go 1.17
description: Read before changing tidy.rs, locate.rs or graph_first, or the recorder's proxy rule (lacked)
---

Thread "Build package loading", 2026-12-09. PR 98 `feat(golist): list a main module older than Go 1.17 as the go command does`. Slice: one main module with requirements whose go line is older than 1.17 (or absent, which is 1.16). `NeedsGo::Unpruned` is gone. Server: nothing new to pass. Decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md`, "A main module older than Go 1.17".

Go 1.27 facts (source `cmd/go/internal/modload`, each held by a seed of `unpruned.txt`):
- `loadFromRoots` calls `expandGraph` first for such a module: every go.mod below the requirements is read, whatever the go lines below. Any trouble (missing .mod, missing go.sum line, too-new go) stops go, exit 1, also for an unused requirement.
- `importFromModules` gets the graph at once: a module that only a dependency names can make an import ambiguous.
- `updateRequirements`: the first import of a main package from a module go.mod does not name sets the package error ("imports X from implicitly required module"), every later external import of that package is marked direct, and `updateUnprunedRoots` stops when a direct module is no root. So two such imports in one package stop go, also from one module. Test imports are a unit of their own, error never shown.
- Every require line must equal the selected version, the go line too: a dependency with go >= 1.21 puts `go` into the graph and stops an old main. A require line for the main module itself stops (pruned mains pass over it).
- `hasRedundantRoot` (a root with the main's path, or two adjacent roots of one path) makes `LoadModFile` update the roots at once, so go stops over go.mod before it reads Go files named on the command line. Without one, the files are read first (`FilesStop` wins).
- `// indirect` comments decide `Indirect`, imports do not.
- go 1.14 to 1.16 with a vendor directory: go says "updates to go.mod needed, disabled by -mod=vendor" where the directory does not fit (recorder rule in `reason`).

Code: `Module::is_pruned`, `Module::has_redundant_root`, `Mains::is_unpruned`, `modules::graph_first` (graph or Stops, None for other mains), called by `locate` and by `tidy::selection`; `tidy::first_implicit`, `check_imports`, `roots_selected`, `check_lines` (called by `named::first_walk`). A workspace member with an old go line gets none of this.

Proof: 648 seeds (31 in `unpruned.txt`, work.txt 153), 149,990 edited records in five recordings (seeds 931, 941 `-base unpruned`; 932 all; 933 `-base work`; 942 `-base files`), 36 breaks all caught, marker loads 472 of 473 equal and none declined, real module 233 packages equal, 47.1 ms against 67.9 ms warm go list, 7.7 against 31.2 MB, older cases within 0.07% of main.

Lessons:
- Breaks showed two calls of `graph_first` that nothing needed (before patterns, before named files): the check after the walk asks anyway. Also dead: `requires_two_versions` and an `is_pruned() ||` guard, both covered by `roots_selected`. Removed.
- A seed for "main requires itself" needs that module in the cache, else the graph stops first and the seed proves nothing.
- Recorder rule `lacked` (PR 94) knew one wording for a refused fetch from a proxy directory. There are three: `reading file://`, `read \"file://` (a directory in the file's place, JSON-quoted in a package error) and `<mod>@<v>: open <proxy>/...: not a directory`. A rule "any path below the proxy dir" is wrong: a random edit runs go inside the proxy dir.
- The last 2 differences of 39,995 came from the recording of all seeds, not from `-base unpruned`: a named file with `import "C"` met the old go line there. Always record from all seeds too.
- Waiting for a recording: the done flags of earlier runs are stale, remove them before waiting.
- Real old modules in this machine's cache for a benchmark: go-cmp v0.6.0, fatih/structtag v1.2.0, fatih/camelcase v1.0.0, uritemplate/v3 v3.0.2, BurntSushi/toml v1.6.0 (all go < 1.21, no requirements).

Next (order mine): `...` without modules, GOPATH packages, lax go.mod parsing, vendor, versioned and go.work replace, a cache of scanned directories.
