---
name: rgopls completion of members of packages the file does not import
description: Read before touching completion/members.rs, completion/sources.rs or the stdlib manifest
---

Slice 4 of "Build code completion" (2026-12-19). gopls's `unimported`
in `completion/unimported.go`: after `name.` where `name` is no
package of the file and no typed expression.

Built:
- `completion/members.rs`: the order of gopls's search, which stops
  at the first source that adds an item: packages of the view of that
  name that the package imports, Go's library, the other packages of
  the view, the packages a file of the package imports by that name
  (`explicitPkgName`). The module cache index comes last: rgopls
  refuses it by name where `GOMODCACHE` holds modules, and answers
  nothing where it does not.
- `exported(file)`: the members from `File::workspace_symbols` (gopls's
  `symbolizeFile`), each function with `funcParams` and
  `funcSignature`, printed with `gofmt::print_bare`.
- `completion/sources.rs`: `Sources`, and `Want`. A completion that
  needs more of the server answers `Completion::Wants(Want)`:
  `Unimported` (goimports' go env) or `Members(name)`; the server
  fills the sources and asks again (`serve/completion.rs::fill`,
  `serve/unimported.rs::members_named`).
- `stdlib/symbols.tsv` has a fifth column, the signature of a
  function; `stdlib::symbols_of` and `at_least` (`versions.AtLeast`).

gopls facts:
- Items go straight to the list with the matcher's score; they skip
  the deep search. A prefix filter (`usefulCompletion`) comes first:
  the lowered runes of the prefix in order in the lowered name, `_`
  matches all.
- A function without parameters gets no call snippet (its params are
  nil): `time.Now` inserts `Now`.
- Import edits that fail leave the item without edits (gopls ignores
  the error); in `unimportedPackages` the item is dropped instead.
- The labelDetails are always set: detail the signature without
  `func` (empty for others), description the path.
- `findPackageIDs` walks a Go map, so two packages of one name come in
  any order; rgopls takes the order of the graph (by ID).
- A recorder trap: a word ending in `.` at the end of a line selects
  the name on the next line. The seeds put each word in its own block.

Proof: `completedm.tsv` (2 editors, 3 heads including a `go1.22`
build constraint, 17 words): every answer equals gopls's. Of 14
breaks of `members.rs` the gate catches 12; the unnamed parameter is
caught by a unit test; the order of "ours" before "explicit" passes,
since `defs/d.go` imports `lib` by its own name explicitly, which the
explicit step also finds. verify-rgopls `completion-members-same`
equal. Marker: 31 of 71 completion/ tests pass (6 new: issue59096,
issue60545, issue62560, issue62676, randv2, unimported-std); full
marker run 203 pass.
