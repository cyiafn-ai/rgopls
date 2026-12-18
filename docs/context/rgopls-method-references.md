---
name: rgopls references to methods
description: Read before touching method references, serve/correspond.rs or references/methods.rs
---

Thread "Build remaining smaller LSP features", 2026-12-18.

Built: references to methods (gopls `ordinaryReferences` with
`expandMethodSearch`). `golang/references/methods.rs` matches uses
whose effective receivers (`EnsurePointer(recv)`) implement each other
either way; `serve/correspond.rs` widens an exported method's search
with the methodsets index (`msets::search`, `Relation::EITHER`) over
the workspace packages, adding each corresponding method's
(package path, object path) and its package to search with its
transitive importers.

Proof: 8 more marker tests (references/genericmethods, interfaces,
issue58506, issue59851, issue60622, issue60676, issue67978, test).
Seeds `referencedm`, `referencedma`, `referencedml` (three files, each
under 1 MB). Random group `referencedm` (source 22, kind 24): 71,504
answers equal gopls or refused by name (5,372 refusals for packages
with assembly files, since `defs` has `a.s`); one record differs in
diagnostics timing.

Speed (three runs, keystroke then refs of an interface method in a
file of 100 types): 1.8 ms against gopls 8.0; 2,000 types 44 against
123.

Traps:
- `recorded::compare_on_by` stops at the first record that differs,
  so its count is not the number of differences: dump all answers
  and diff by id to count.
- Seed sessions hold at most about 100 asks; the Rust replay stops
  after that (use `inHundreds`).
