---
name: golist go.work replace lines
description: Read before changing Replacements::new, work.rs replacements, or golist warnings
---

Thread "Finish native go list edge cases", 2026-12-11, PR 121. Proof: seeds work 175, vendor 54; final 60,000 edited records equal; 18 of 19 breaks caught, the miss then seeded. Also: with -mod=vendor a replaced-but-not-required import is declined (alone Stops; workspace Go 1.27 panics "add is not empty" -> WorkStops). Requirement helpers live in `src/requires.rs`. Decisions mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md` "The lines of `go.work`".

Design: `replace::Written` (syntax, replaces, data, root) feeds `lines`; `Replacements::new(modules, work_dir, of_work)` puts go.work lines first, skips module lines a go.work wildcard covers or whose version go.work names, and `highest` skips module lines for a path go.work replaces. `work::replacements` maps directive errors to `WorkDirective`; a clash or a main module replaced at all versions is `WorkStops`. An empty workspace never reads the go.work lines (Go makes a command-line module).

Older faults found by the recordings, fixed in the same PR:
- `ModuleGraph::build_list` iterated a HashMap: `path_in_cache` took a random module when two replacement dirs nest (x => ../x, y => ../x/sub). Now `modgraph::sorted`, shared with vendor.
- A vendored workspace warns `go: ignoring requirement on excluded version` per require its own module excludes, in file order (`gomod::ignored_excluded` -> `Mains::warnings` -> `Session::warnings`).
- In a workspace, TooNew stops Go only if the walk asked the graph (`Graph::has_required() || has_stray()`).
- A go.work with no `use` line: Go makes a command-line module and reads neither go.work replace lines nor vendor, so `WorkWithoutModules` comes first.
- A workspace's direct modules come from every require line, excluded or not (`gomod::direct_paths`, `Mains::direct`): shows as `Indirect` in vendor mode.

Recorder: work.go uses `linesDeclines` for go.work lines; workFatal knows "is replaced at all versions in the go.work file"; `cachedDeclaresOther` adds declares reasons when Go stops with "used for two different module paths". mutatework.go pool `workReplaceLines`. `lacksSum` counts only used hash files (`usedSums`: go.work.sum plus go.sum of each `use` dir). Go fetches a replaced-not-required module version without keeping its hash (GOSUMDB off): when the answer has an import error below a module replaced by an unhashed version (`unhashed`, `importsBelow`), noSum is accepted; golist declines there by design.

Lesson: a record that differs on some runs only points at HashMap order in golist; rerun the full file 4 times before trusting "equal".
