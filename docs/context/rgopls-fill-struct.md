---
name: rgopls fill struct
description: Read before touching codeaction/fill.rs, filled.rs, matching.rs, zero.rs or commentmap.rs
---

# Fill struct (slice 6 of code actions, PR 180)

Built: `golang/codeaction/fill.rs` (fillstruct.Diagnose: titles),
`filled.rs` (the fix, populateMissingFields), `matching.rs`
(fillreturns.MatchingIdents), `zero.rs` (x/tools ZeroExpr, TypeExpr and
populateValue as text), `golang/commentmap.rs` (Go's ast.CommentMap),
gofmt `print_commented` (Go's CommentedNode). Marker 181 (+4:
fill_struct_go126, fill_struct_go127, extract_variable,
extract_variable_resolve). fill_struct and fill_struct_resolve still need
go/ast and go/token checked.

## gopls facts

- Literals: the enclosing path innermost first, then the cursor's subtree
  (not the cursor) where pos <= end and end >= start. A pointer is
  dereferenced; a type parameter is refused by name here.
- The count starts at the fillable fields (same package or exported).
  A non-KeyValue element skips the literal. From go1.27 (file version) a
  key can name a promoted field: each embedded struct on its path adds its
  fillable fields minus one, once. Skip when the count is 0 or equals the
  elements.
- Anonymous title: "anonymous struct{ " then "name: Type.String(); " while
  the text is at most 38 bytes, then "...", then " }". The printedCount > 3
  check never decides (four fields exceed 38 bytes).
- Values: the best fuzzy match of the field name among MatchingIdents
  (defs before pos in scope at pos, not in the assignment around pos, not
  type names; exact type first, else every equivalent type), else
  populateValue; an invalid value drops the field.
- Text: "_{\n", each old element with its own CommentMap comments, the
  comments between elements, then "Name: value,\n", "}", gofmt, indented
  by the Lbrace line's whitespace with empty lines dropped. A comment
  inside a plain expression element belongs to the statement, so it comes
  out before the next element.

## Proof

Seeds `structed`, `structeds` (titles, two halves), `structedr`,
`structedq` (resolve, two halves), `structedv`, `structedw` (variants:
broken, renamed and dot imports, go1.26), recorder `dump/structs.go`.
Random source 25, kind 28 (`record.sh structed`): 4 of 5,007 differ, all
gopls load timing. Breaks 63: 48 caught, 15 change nothing (2 dead checks
removed). Bench resolve after a keystroke 0.84 vs 3.51 ms (100 funcs),
11.1 vs 44.5 ms (2,000).

## Traps

- Seed files must stay under 1 MB: split a group by halves of its asks.
- A break that leaves a variable unused does not compile: write breaks as
  `&& false` so they measure behaviour.

Next: quick fixes, organize imports, the inliner.
