---
name: golist replace lines with a version
description: Read before changing golist replace.rs Target/Replacement, modinfo describe, used_twice, or the replace recorder
---

Thread "Finish native go list edge cases", 2026-12-10. PR 110 (versioned replace). Proof: 807 seeds, 99,999 edited records (1402-1405) equal, 20 of 21 breaks caught (1 equivalent). In a workspace `used_twice` must use only main modules (rootModules), and run before graph reads, else false Stops. Decisions mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md` "Replace lines".

Design: `replace::Replacement` (`Dir { written, dir }` / `Module(Release)`) is a line's right side; `Target` (`Dir { shown, dir }` / `Module(Release)`) is what `Replacements::of` returns. `fetch`, `summary` (modules.rs), `describe` (modinfo.rs), `path_in_cache` (roots.rs), `in_replacement` (locate.rs) branch on it. `Required::replace` is `Option<Box<Required>>` (the old `Replaced` struct is gone). `in_cache(session, actual, declared: &[&str])`: a replacement's go.mod may declare the old or the new path. `tidy::used_twice` = Go's `checkMultiplePaths` (build list if the graph was read, else main modules' roots).

Go 1.27 quirks found by recordings:
- `rawGoVersion` is keyed by module version and filled by whatever file was read under that version. A replaced module's GoVersion is the one kept for its OWN version if some other module is replaced by that exact version, else the replacement's (`kept_go_version` in modules.rs).
- Replacement go.mod declaring a third path: package error `X@V (replaced by Y@W): parsing go.mod:\n\tmodule declares its path as: ...`. Not built: `DependencyGoMod`; the recorder maps it with `declaresOther` in main.go.
- Replaced-but-not-required module with a version target is fetched first (missing sum or download is the answer).

Recorder: `replaceLine.isAsked` (non-full or gopkgin new version, `go`/`toolchain` path) is the Directive("replace") rule; `replaceClash` compares path+version; mutator `replaceLineFor` names cached modules as targets. A scratch recorder copy with `-work /tmp/rgx` can show raw go output beside a running recording.

Survey: syncthing 740 packages equal (was declined). loki stops at a replacement dir the proxy zip lacks; traefik at NewerGo (toolchain line).
