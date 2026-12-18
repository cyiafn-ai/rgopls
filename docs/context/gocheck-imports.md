---
name: gocheck slice 13a, imports
description: Read before slice 13b (package unsafe) or 14 (type parameters), or before wiring gocheck into the server
---

Thread "Build the Go type checker", 2026-12-12, Fable 5.2 high. PR 132 (`feat(gocheck): check imports of packages as go/types does`). Slice 13a: imports of packages checked from source into one store. `unsafe` and `C` are still declined by `built` (13b, cgo later). Design: `crates/gocheck/src/CLAUDE.md` ("Imports"); results, bench, breaks: crate `CLAUDE.md`.

API (final, differs from the 2026-12-11 agreement in `&self`):
- `pub trait Importer: Debug + Sync { fn import(&self, store: &mut Store, path: &str, dir: &str) -> Result<PkgId, String>; }`, `Config.importer: Option<&dyn Importer>` (Config stays Copy). `Err(msg)` is Go's `could not import P (msg)` with a fake package. The package must be in the same store and complete. Dependencies first is the tested way (1.3 M records); an importer may also call `check` inside `import` (one test, `tests/imports.rs`).
- One row of positions per store like Go's FileSet: `Store::next_pos`, `Checked.base`; an error part can lie in a file of another package.
- `FileInfo::import(spec)` is the PkgName of an import spec (Go's Implicits for one without a name).
- `Checked.stuck` reads the store's sticky flag: after a stuck dependency every later check in that store says stuck.

Code: `imports.rs` (import_package, import_spec, dot_import, close_imports, unused_imports), `selector.rs` (`qualified`, `alternative` = lookupError cases, Go's `tail`), `Checker::looked_up` (a selector hands the object of its base name to `ident`, saves a second lookup), `gotypes::Qualifier::Name` writes the quoted path when two packages among this one and its transitive imports share a name (`shared`).

Go facts: map-order errors need a canonical order on both sides: dot-import `X redeclared in this block` at one dot by name; `already declared through (dot-)import` by (place of the package's object, message, place of the import). The recorder must sort `redeclared` runs only at the dot of a dot import (two parameters of one name in an inherited constant value are also a run at one place). A package named `_` or without a name: `invalid package name`; `init` as import name or package name: `cannot import package as init`. A fake package counts as used and misses nothing. `tail(s)` gives a one-character name whole. `(but have X)` is the first exported name in sorted order that folds equal. Go 1.27 struct literal keys use lookupFieldOrMethod with foldCase and addressable=false, so the hint can be a method of an embedded struct but not one of its pointer. A PkgName has no scope position (seen in the whole file, also before a late import). Go's `lookupScope` uses `env.exprPos`, unset in a normal check, so Rust passes Pos::NONE.

Mistakes only the large files found (hand packages now): `checkFieldUniqueness` compares by Go's id (`same_id`), not by name; `is_declared` in cycles.rs bounded its walk by this package's declaration count and declined a one-declaration package with `q.E{}` (alias in another package) as Deep: a name without a declaration here is complete.

Break round lessons: 370 breaks (281 one-line, 89 by hand), 28 harmless. The 300k step caught two I had argued harmless: `is not a type` for an invalid operand is not always a follow-on (first name of the selector is a variable that waits for itself: no error yet), and the `addressable` flag of the struct-literal hint. Breaks that do not compile because of dead code: reword with `&& false`, `|| true`, `if false { .. }`. Worker copies in /tmp/brk/wN: sync with tar and touch, 2 workers per 4 cores, a 300k run takes 5 to 10 minutes each.

Proof: 1,311,874 records seeds 1-5 agree (312,316 full with an import); hand gate 1,194 packages (recorded.tsv first 1,200 records, recorded2.tsv 749 kB of 1 MB); callgrind old cases +0.18..+0.66% (about 8 instructions per identifier); check/imports 1.11 ms vs 11.0. The server test `the_seeds_with_selection_ranges_get_the_answers_of_gopls` failed once in the gate under load and passed alone.

Record format: after the main package's file words, `:path` (escaped) starts a dependency whose files follow; a package can import those after it; checked last to first; places in dep files print as `1a17`. Word order of a record: endless (any ring), unbuilt (any package), then the first package in check order that overflows or panics (`settled` in `tests/loading.rs`).

Scratch (lost with container): recorder /tmp/gocheck-rec24, /tmp/s24 (q.sh [-v ver] a.go [:path dep.go], one.sh, cmp.sh file.tsv, final.sh, ddmin.py), breaks /tmp/brk/gen21.py, run21.py, hand22.py, bigall21.py, callgrind /tmp/cg (mk.py copies imports.rs too). Never tail the gate log raw: a failing server test prints 200 kB.
