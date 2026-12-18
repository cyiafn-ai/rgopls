---
name: rgopls definitions
description: Read before references, hover, type definition or the linkname, embed and doc-link definitions
---

Lead thread, 2026-12-13, PR 137 (`feat(rgopls): answer textDocument/definition as gopls does`; merge state in port-progress.md). Rules: `crates/rgopls/src/golang/definition/CLAUDE.md` (what gopls does, proof, break account), `serve/CLAUDE.md`. This note keeps what is not there.

Reuse for the next request about a place:
- `serve::lookup::place` returns `Asked { selection, uri, view, kind }`: the shared start of highlight, selection and definition.
- `golang::objects::at` = gopls's `objectsAt` (name at a place and its object; clause variables of a type switch, embedded fields, import specs).
- `Typed::place` + `typecheck::rows::Rows`: the file and offset of a store position; `golang::find::function`: the enclosing function.
- `golang::definition::texts::{header, in_assembly}`: package clause and imports of a file in gopls's header mode; the `TEXT ·name` line of an assembly file.
- Refused by name, to build later: assembly and template files, `//go:linkname`, `//go:embed`, doc links (any comment with `[`), a file to go to whose package clause does not parse, built-ins when the view did not load package `builtin`.

gopls facts (v0.24.0):
- Order in `golang.Definition`: import, package name, linkname (one-line range, line starts `//go:linkname`), embed, doc link, return, branch (goto to the label; break/continue to the labelled statement; stops at a function literal with nothing), objectsAt, embedded field, body-less function to assembly, object location.
- gopls looks a file's package up by the URI as the editor wrote it: `dir/../a.go` answers `no package metadata for file <URI as written>`. rgopls passes the URI as written to `checking::package_of` (highlights too).
- gopls's type check reads the package's assembly files; a listed one that is missing fails every request in the package with `stat <path>: no such file or directory`. `typecheck` declines such a package and a check stands by the stamps of assembly files too.
- go/packages drops the compiled files of `unsafe`: its import answers `package "unsafe" has no readable files`.
- Every clause variable of `switch v := x.(type)` is declared at `v`.
- gopls logs `background imports cache refresh starting` 30 s into a session: seed sessions hold at most 100 asks.
- Seed files of a listed workspace package must be on disk, or gopls logs `diagnostics failed: stat` and rgopls says UNCHECKED.

Proof: 19 seeds equal; 5,016 random sessions: 5,012 equal, 4 declined (3 package clause, 1 unchecked). Breaks: 151, 134 caught, 17 harmless. Speed (keystroke + definition, median of 100, best of 5): 100 functions 0.27 ms vs 1.59; 2,000 functions 3.10 vs 16.21; 20 files x 100 3.11 vs 9.80; peak 21 MB vs 181.
Marker tests: 26 pass (new: definition/branch_issue73797, issue78553, nearby, return, fixedbugs/issue66876). The other definition tests need hover, generics or std imports.

Tools and lessons: seeds `$W/dump -gopls $W/gopls -sessions=0 -about=defined` (25 s), random `-sessions=5000` (33 minutes, output only at the end). `serve/tests/defs.rs` is generated from `dump/defined.go` by a scratch script (lost with the container): keep the two in step by hand. A recorded message after one unquote is Go-quoted: a line feed is `\\n` in a refusal test's replacement text. Hand-computed offsets in unit tests were wrong three times: count from Go's rules, then fix the test. Break tool needs `RUSTFLAGS='--cap-lints warn'` so breaks that leave code unused compile.

Next: references, hover, type definition; then the refused directive and doc-link definitions; caching parsed files per stamp.
