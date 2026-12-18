---
name: golist vendor directories
description: Read before changing golist vendor mode (vendor.rs, -mod=vendor) or its recorder rules
---

Thread "Finish native go list edge cases". PR 114 (2026-12-10, one main module, go >= 1.17) and PR 118 (2026-12-11, go.work workspace with `## workspace`). Decisions mine, not confirmed by the owner. Full Go facts are in `crates/golist/CLAUDE.md` "### Vendor directories".

Design: `vendor::Vendor` (Absent / Unused(reason) / Used(Box<Vendored>)) on `Mains.vendor` and `Work.vendor`; `vendor::find` runs in `gomod::read` right after the go line (so the go 1.14..1.16 decline comes before other stops). `Vendor::settled` -> `Vendored::settle(mains, written_requires, replacements)` (Go's checkVendorConsistency for all mains, plus initVendor's root check for a module alone) also fills `selected`; `build_list()` (sorted by path) is the vendor graph for `roots::path_in_cache`, `locate::in_replacement`, `tidy::used_twice`. `Mains::vendor_dir` is beside go.work in a workspace.

Go quirks found only by recordings:
- With -mod=vendor `PackageModRoot` is "", so every non-GOROOT package is read by go/build, never the index. `dirInModule`'s has-Go-files still uses the index.
- `# path => dir` can list a package at version "": importing main package gets `imports P from implicitly required module`.
- Two "ignoring package" warnings come out in racy order: `NeedsGo::UnlistedTwice` (workspaces too).
- modules.txt first line `## workspace` decides used/unused; reasons differ by mode.
- -mod=vendor treats a wrong `// indirect` as a go.mod change (readonly does not): a module alone requiring one module twice, last line indirect, stops Go (`Module::drops_indirect` -> needs_change).
- Workspace used_twice: graph TooNew -> Stops only if the walk found a package (else WorkStops); Download -> Download; Sum -> Sums (recorder accepts NoSum after a missing hash before any stop).

Proof PR 118: 47 vendor + 158 work seeds; 60,000 edited records (1701 vendor, 1702/1704 work) equal; 27 of 28 breaks caught by seeds, the Sum one only by recording 1704 (two valid answers, cannot be a seed).

Left: go 1.14..1.16 with vendor (unpruned graph), judged rare; skipped for go.work replace lines.
