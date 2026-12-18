---
name: gocheck slice 11a, function and method declarations
description: Read before slice 11b (statements, calls) or a recording; Go facts on funcDecl and methods
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. Slice 11a: `func` declarations without type parameters, with no body or `{}`. `crates/gocheck/src/CLAUDE.md` ("Functions and methods") and the crate `CLAUDE.md` (results, break tally, `check/funcs`) hold the design. gocheck-builtins.md has slice 10, gocheck-plan.md the order.

PR 122 (`feat(gocheck): check function and method declarations as go/types does`). Proof: 1,312,881 of 1,312,882 records agree; breaks 270 -> 31 pass, all explained; `check/funcs` 9.6x faster than Go; old cases +0.1 to 2.0% instructions (init order keeps wait counts, collect_methods skips when no method waits).

Code: `src/funcs.rs` (`Asker` enum for declare_wanted) (declare_func, associate_methods, resolve_base_type_name, func_decl, func_body, collect_methods, check_field_uniqueness, valid_recv, declare_wanted). `signature::signature` with receiver (`collect_recv`, `receiver_base`). `Declares::Func`. initorder keeps `deps` (find_path) and `succ` (funcs removed). gotypes: `lookup_impl` (Go's lookupFieldOrMethodImpl, finds methods of a defined pointer type) and `Walk::consolidate` runs at `descend` only.

Go facts:
- funcDecl sets the signature in place; a grey func keeps its type; a Func on a cycle counts as neither value nor definition; single-func cycle: `invalid cycle in declaration: f refers to itself`.
- collectMethods runs after typeDecl and at the start of packageObjects for types already typed; it reads obj.typ again (a grey cycle may have made it Invalid); validRecv and checkFieldUniqueness are delayed.
- missingMethod calls objDecl on found methods (and fold-case ones when a cause is wanted) and uses the Impl lookup; implements answers early (invalid, empty type sets, not an interface) before that.
- consolidateMultiples runs only when the lookup goes a depth down: comparing two embedded interfaces earlier computes type sets and reports errors early (bug on main too, fixed here).
- `...` in a receiver or non-last param: soft "invalid use of ..." (InvalidSyntaxTree); a receiver `T[int]` is generic: declined.
- Go 1.27 `Named.Underlying()` asserts when the RHS is not set yet; one recorded package hits it where rgopls declines as overflow (known, also on main).

Lessons:
- one.sh diffs need `diff -B go.txt <(cat rust.txt; echo)`.
- `/tmp/s11/ddmin.py` (token-level ddmin with a custom predicate) shrank a 30-line record to 4 lines in about 20 minutes; shrink.py skips `panic`, ddmin does not.
- Release builds give no symbols in a backtrace: use a debug `cargo test` run to see where the checker recurses.
- Record again after any recorder change before comparing; old files lack new `unbuilt` rules (loop.sh drops those).
