---
name: rgopls fill switch
description: Read before touching golang/codeaction/cases.rs, addimport.rs or the fill struct slice
---

# Fill switch (slice 5 of code actions, PR 179)

Built: `golang/codeaction/cases.rs` (gopls fillswitch.Diagnose and its
fix), `golang/codeaction/addimport.rs` (x/tools refactor.AddImport),
`golang/implementers.rs` (`Implementer::assignable`, `by_name`),
`objects::type_of` (Go's Info.TypeOf), `File::renamed`, `File::given_range`.
Marker 177 with PRs 177 and 178 merged (172 before): fill_switch and
fill_switch_resolve, and three completion tests (cast, imported-std,
issue79325) that were not in the pass list after PR 177.

## gopls facts

- Diagnose skips subtrees outside the range; only switches without a
  default clause. The subject's type comes from Info.TypeOf, so an alias is
  not Named and gets nothing; a universe type gets nothing; a generic named
  type is refused by name here.
- Candidates come from the declaring package's scope in name order. Type
  cases are the assignable types (identical, or a pointer whose base is the
  type's underlying pointer, for a non-interface type); existing type cases
  strip one pointer. Constant cases are identical in type, reachable and not
  already a case.
- Each case is "case [*][prefix.]name:\n", a tab before every line after
  the first. The default is `panic(fmt.Sprintf("unexpected T: %v", x))` (`%T` for a
  type switch) when the subject is a dotted path, adding the fmt import,
  else `panic("unexpected T")`.
  Import edits come before the insert at the closing brace.
- Edits' offsets are counted in the checked (repaired) text and mapped with
  the text as given.
- AddImport: a dot import gives prefix "" if the member resolves to the file
  scope; a named import gives "name." if the name resolves to that PkgName;
  otherwise FreshName (fmt, fmt0, fmt1...). Where it goes: before the first
  spec of a grouped first import with a std path and specs (blank line when
  the first spec is not std), else at the Rparen of a group, else
  "import ...\n\n" before the first decl (at its doc comment).

## Proof

Seeds `filled` (7), `fillednodes` (3), `filledv` (8), recorder
`dump/filled.go`. Random source 22, kind 27 (`record.sh filled`): 16 of
5,009 differ, none in an "Add cases" answer (gopls load order, diagnostic
timing, the d_test gap). Breaks 43: 35 caught, 3 found redundant checks
(removed), 5 change nothing. Bench: keystroke plus fill 0.64 vs 2.73 ms
(100 funcs), 8.92 vs 34.76 ms (2,000); 30 vs 172 MB.

## Traps

- A recording on a busy machine races gopls's diagnostics after a reload on
  import changes. Seeds that import "unsafe" instead of "strings" record
  stably.
- The replay harness can panic in teardown (DirectoryNotEmpty) on 5,000
  sessions; replay random records in chunks of about 1,250.

Next: fill struct (done in PR 180, see rgopls-fill-struct.md), quick fixes,
organize imports, the inliner.
