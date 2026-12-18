---
name: rgopls type definitions and the marker-test ranking
description: Read before picking the next request to build, or touching golang/typedef.rs
---

Lead thread, 2026-12-14. PR 164 merged (main d29697a; plan doc rev 370). Marker 70.

Ranking of the 335 failing marker tests by the first missing method (marker run of 2026-12-14): CodeAction 103, Completion 73, Rename 29 (+3 PrepareRename), Implementation 13, SemanticTokensRange 9, Symbol 6, InlayHint 5, PrepareCallHierarchy 4, SignatureHelp 4, Diagnostic 3, TypeDefinition 3 (done), CodeLens 2, ExecuteCommand 2. Also 8 refs to methods, 12 hover tests (std "Added in" footer, analyzer diagnostics such as "unreachable case clause", doc links, asm, linkname).

Implementation done (PR 165): see rgopls-implementation.md. Then rename.

Was planned: Implementation (gopls `golang/implementation.go` 1,118 lines + `cache/methodsets` 487: a methodsets index per package with fingerprints, local and global search, function-signature implementations, its own unify for generics; several PRs). Then rename.

What PR 164 built:
- `golang/typedef.rs`: `of` = gopls TypeDefinition (FindByPos path, innermost Expr whose type is known; Ident -> object type, else Types; `switch v := x.(type)` name -> x via `objects::switched`, now pub). `type_names` = typeToObjects (Alias/Named obj, Pointer/Slice/Array/Chan elem, Tuple parts, Signature results, Basic -> universe lookup by name). Hover's receiver link uses it (first name).
- `serve/definition.rs`: `type_locations`; `in_go` shared via `enum Sought { Target, Typed }` (closures over `&Seek<'_, W>` hit "FnOnce not general enough"). Errors: "no enclosing expression has a type", "cannot find type name(s) from type <TypeString with full paths>", "can't find type definitions for file type <kind>" (asm and tmpl too).
- Recorder `typedefed` (`dump/typedefed.go`, text `defsKinds`; `defsTypes` is taken by hoveredtype.go). Random = `definedSession(rng, method)`.

Known gap found (older, not typedef): after an edit that changes imports, rgopls diagnoses later than gopls (a job with a due time), so the session replay loses step: 11 of 5,000 typedef sessions, same for definitions and hovers (hover record 731). Worth a fix: it hides answers in random proofs.

Trap: the first recording on a cold machine races gopls's "Finished loading packages" against diagnostics; record three times and take the two that agree. `rgopls-d...` test binary is under target/{release,debug}/build/rgopls/<hash>/out/; gdb works on the debug one.
