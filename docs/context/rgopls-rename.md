---
name: rgopls rename
description: Read before touching golang/rename, serve/rename.rs, or the next rename slice
---

Lead thread, 2026-12-15. Slice 1 = PR 166: prepareRename in full, rename of objects only their package names. Refused by name: exported (object path), methods, package rename, signature at `func`. Marker 97 (14 rename tests).

Built: `golang/rename/{mod,check,uses,edits,doc,kinds,ordinary,receivers,signature}.rs`, `serve/rename.rs`, `Ability::RenameFiles` (resourceOperations list holds "rename"), `recorded::compare_on_by`, `recorded::scratch` now in scratch.rs, `objects::at` gives the import NAME ident as node for a named import (gopls does). Doc links: only links to a renamed import are built (`doc::link_names`); exported links come with renameExported.

gopls facts:
- Edits' offsets are counted in the checked (repaired) text but mapped with the text as given (and overlay lines). rgopls maps with `file.given()`.
- Placeholder at `func`: print each field from the (repaired) tree, then reparse "package p\nfunc _[..](..) (..)" and print the FuncType bare. FuncDecl's FuncType spans the name.
- PrepareRename errors become `null` except the package-clause branch and FileOf/kind errors.
- documentChanges order is a Go map: recorder sorts by URI (benchmarks must sort too). "would make it unexported" names a random use: recorder writes `$USE`.
- An import's doc comment is never edited; words inside `//go:` directives are not words.

Recorder: seeds `renamed` (prepare + conflicts), `renamedto`, `renamedx`, `renamedd` (d.go tokens + `renamedMore`: break-round seeds, a broken file, package clauses with an editor that renames files); random source 17, kind 19 (`record.sh renamed`, ~33 min). Record seeds one at a time: parallel recordings race gopls's load messages. Test `serve/tests/renames.rs` accepts an rgopls refusal frame in place of gopls's frame with the same id and asserts counts.

Proof: seeds equal (147 refused). Random: 60,067 equal, 2,569 refused, 0 differ; 974 lost in 145 sessions (138 after a refusal where gopls's answer came with a second message). Breaks 58/74; 8 pass (uses sort, word step, self receiver, `{}`, and unseeded: dot import, //line, main package clause, broken file on disk). Bench (scratch /tmp/rn/bench_rename.py, lost): 0.65/3.37 ms (100 funcs), 7.16/37.26 (2,000), type over 20 files 14.81/32.68.

Gate lesson: this slice was written without running clippy; 44 findings (nesting max 3 blocks, wildcard arms, 60-line fns, multiple impl blocks across files forbidden). Run clippy early.

Slice 2 = PR 167 (exported names across packages). Marker 104. Built: `objectpath/decode.rs` (`object`; only paths `of` writes, no `r` step since `of` declines generic methods), `rename/global.rs` (`across`), `kinds::global` (refuses methods), `serve/rename/{mod,global,written}.rs` (`Files::checked`, `Files::package`, `Pending`), `dependents::reverse`.
- gopls checks unrelated packages in Go map order: "breaking references from packages such as" names a random package; test `steady()` writes `$PKG` and `$USE`.
- Seeds `renamedg/gx/gu` (refs folder; mid has package-level, local and field `Renamed`). Recorder needs an absolute `-gopls` path.
- Random: 62,294 equal, 1,115 refused (452 signature, 400 package, 263 methods), 0 differ. Bench 40 importers 1.76 vs 20.41 ms.
- Break tool trap: label breaks by their list index, I misread one survivor's index once.

Slice 3 = PR 168, methods: see rgopls-rename-methods.md. Next: package rename (file moves), ChangeSignature.
